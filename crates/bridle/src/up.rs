//! `bridle up`: at boot, make sure this machine's orchestrator is running in a tmux pane tagged
//! `@bridle=orchestrator` (one per machine, rule ma8e). Idempotent; honours `~/.bridle/no-autostart`.
//! `--install` writes a launchd plist / systemd user unit that runs it at login/boot (never runs
//! `launchctl`/`systemctl`/`loginctl`); `--print-tmux-hooks` prints the tmux-resurrect snippet that
//! keeps the pane tag across a tmux restore. Ticket f8f9.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, anyhow};
use bridle_api::discovery;
use bridle_api::machines::MachineMap;

use crate::cli::{Cli, UpArgs};
use crate::error::CliError;
use crate::launchd::xml_escape;
use crate::render;
use crate::systemd::quote;

const TAG: &str = "orchestrator";
const SESSION: &str = "bridle";

/// The two tmux-resurrect hooks for the user's tmux.conf. `##` survives run-shell's format
/// expansion, so the pane tag is read when the hook runs, not expanded early.
const TMUX_HOOKS: &str = r###"# bridle: keep @bridle pane tags (the orchestrator's) across tmux-resurrect
set -g @resurrect-hook-post-save-all 'tmux list-panes -a -F "##{session_name}:##{window_index}.##{pane_index} ##{@bridle}" | grep -v " $" > "$HOME/.bridle/pane-tags"'
set -g @resurrect-hook-post-restore-all 'while read -r t tag; do tmux set-option -p -t "$t" @bridle "$tag"; done < "$HOME/.bridle/pane-tags"'
"###;

fn tmux(bin: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("running {bin}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Starts the orchestrator if no pane carries the tag. Returns what it did.
fn ensure_orchestrator(
    bridle_home: &Path,
    tmux_bin: &str,
    command: &str,
    start_dir: Option<&Path>,
) -> anyhow::Result<String> {
    if bridle_home.join("no-autostart").exists() {
        return Ok(format!(
            "{} exists: starting nothing",
            bridle_home.join("no-autostart").display()
        ));
    }
    // A failing list-panes means no tmux server is running yet.
    let panes = tmux(
        tmux_bin,
        &["list-panes", "-a", "-F", "#{pane_id} #{@bridle}"],
    );
    if let Ok(panes) = &panes
        && let Some(id) = panes.lines().find_map(|l| {
            let (id, tag) = l.split_once(' ')?;
            (tag.trim() == TAG).then_some(id)
        })
    {
        return Ok(format!("orchestrator already running in pane {id}"));
    }
    let fmt = ["-P", "-F", "#{pane_id}"];
    let mut args = if panes.is_ok() {
        vec!["new-window", "-d"]
    } else {
        vec!["new-session", "-d", "-s", SESSION]
    };
    args.extend(fmt);
    // The pane's shell starts in the home project's repo, not wherever tmux or the unit's cwd
    // is (br-8bgg); a bare $HOME stalls on Claude Code's folder-trust prompt.
    let dir = start_dir.map(|d| d.to_string_lossy().into_owned());
    if let Some(d) = &dir {
        args.extend(["-c", d]);
    }
    // A shell window first, then the command typed into it (rule tmux-shell-first): a window
    // running the launcher itself closes with the session.
    let pane = tmux(tmux_bin, &args).map_err(|e| anyhow!("tmux {}: {e}", args[0]))?;
    tmux(tmux_bin, &["send-keys", "-t", &pane, command, "Enter"])
        .map_err(|e| anyhow!("tmux send-keys: {e}"))?;
    tmux(tmux_bin, &["set-option", "-p", "-t", &pane, "@bridle", TAG])
        .map_err(|e| anyhow!("tmux set-option: {e}"))?;
    Ok(format!("started the orchestrator in pane {pane}"))
}

pub fn run(cli: &Cli, a: &UpArgs) -> Result<(), CliError> {
    if a.print_tmux_hooks {
        print!("{TMUX_HOOKS}");
        return Ok(());
    }
    if a.install {
        return install(cli, a.force);
    }
    // `up` picks the home itself; with none it refuses and says how to create one.
    crate::home_project::refuse_launcher(None, "bridle up")?;
    let exe = std::env::current_exe().context("locating the bridle binary")?;
    let machines = MachineMap::load(&discovery::bridle_home()).map_err(|e| anyhow!("{e}"))?;
    let (command, project_note) = orchestrator_command(&exe.to_string_lossy(), &machines);
    let start_dir = command_project(&command).and_then(project_repo);
    let message = ensure_orchestrator(
        &discovery::bridle_home(),
        "tmux",
        &command,
        start_dir.as_deref(),
    )?;
    let message = format!("{message} ({project_note})");
    if cli.json {
        render::print_json(&serde_json::json!({ "message": message }))?;
    } else {
        println!("{message}");
    }
    Ok(())
}

/// The command the pane runs and a note on which project it picks. The boot hook has no cwd in
/// any workspace, so the orchestrator goes to this machine's `<host>-home` when `[projects]` has
/// it here (br-rnhp); otherwise `session` resolves the project as before.
fn orchestrator_command(exe: &str, machines: &MachineMap) -> (String, String) {
    let base = format!("{} session orchestrator", shell_quote(exe));
    let home = machines.machine.name.as_deref().and_then(|host| {
        let home = format!("{host}-home");
        let here = machines
            .projects
            .get(&home)
            .is_some_and(|p| p.machine == host);
        here.then_some(home)
    });
    match home {
        Some(home) => {
            let note = format!("project {home}");
            (format!("{base} --project {}", shell_quote(&home)), note)
        }
        None => (
            base,
            "no <host>-home in [projects] for this machine: project from $BRIDLE_PROJECT or the \
             working directory"
                .to_string(),
        ),
    }
}

/// The project a launcher command names with `--project`.
fn command_project(command: &str) -> Option<&str> {
    Some(
        command
            .split_once("--project ")?
            .1
            .trim()
            .trim_matches('\''),
    )
}

/// The repo of `project` without needing its daemon: the running daemon's registry entry, else
/// the `WorkingDirectory` of its installed systemd unit or launchd plist (at boot the
/// `<host>-home` daemon is often not up yet, br-8bgg).
fn lookup_repo(
    project: &str,
    registry: &[bridle_api::types::DaemonInfo],
    home: &Path,
    config_home: &Path,
) -> Option<PathBuf> {
    if let Some(d) = registry.iter().find(|d| d.project == project) {
        return Some(PathBuf::from(&d.repo));
    }
    let unit =
        std::fs::read_to_string(config_home.join(format!("systemd/user/bridle-{project}.service")))
            .ok()
            .and_then(|t| {
                t.lines()
                    .find_map(|l| l.strip_prefix("WorkingDirectory="))
                    .map(|v| v.trim().trim_matches('"').to_string())
            });
    let plist = || {
        let t = std::fs::read_to_string(
            home.join(format!("Library/LaunchAgents/dev.bridle.{project}.plist")),
        )
        .ok()?;
        let rest = t.split_once("<key>WorkingDirectory</key>")?.1;
        let v = rest.split_once("<string>")?.1.split_once("</string>")?.0;
        Some(v.replace("&amp;", "&"))
    };
    unit.or_else(plist).map(PathBuf::from)
}

/// `lookup_repo` against this machine's real registry and unit directories.
pub(crate) fn project_repo(project: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    lookup_repo(project, &discovery::list_registry(), &home, &config_home)
}

/// Drops per-shell temp dirs (fnm_multishells, anything under /run/user or /tmp) from a PATH:
/// they are gone after a reboot, and the boot unit must not depend on them (br-8bgg).
fn stable_path(path: &str) -> String {
    path.split(':')
        .filter(|e| {
            !e.is_empty()
                && !e.contains("fnm_multishells")
                && !e.starts_with("/run/user/")
                && !e.starts_with("/tmp/")
                && !e.starts_with("/private/tmp/")
                && !e.starts_with("/var/folders/")
        })
        .collect::<Vec<_>>()
        .join(":")
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn unit_path(os: &str, home: &Path) -> Result<PathBuf, CliError> {
    match os {
        "macos" => Ok(home.join("Library/LaunchAgents/dev.bridle.up.plist")),
        "linux" => {
            let config_home = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            Ok(config_home.join("systemd/user/bridle-up.service"))
        }
        os => Err(anyhow!("bridle up --install supports macOS and Linux, not {os}").into()),
    }
}

fn render_plist(exe: &str, path: &str, home: &str, log: &str) -> String {
    let x = xml_escape;
    // No KeepAlive: `up` runs once at load and exits; the orchestrator lives in tmux.
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>dev.bridle.up</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>up</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>StandardOutPath</key>
  <string>{log}</string>
  <key>StandardErrorPath</key>
  <string>{log}</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>{path}</string>
    <key>HOME</key>
    <string>{home}</string>
  </dict>
</dict>
</plist>
"#,
        exe = x(exe),
        path = x(path),
        home = x(home),
        log = x(log),
    )
}

fn render_systemd(exe: &str, path: &str, home: &str, log: &str) -> String {
    format!(
        "[Unit]\nDescription=bridle: start this machine's orchestrator in tmux\n\n\
         [Service]\nType=oneshot\nRemainAfterExit=yes\nExecStart={exe} up\n\
         Environment={path}\nEnvironment={home}\n\
         StandardOutput=append:{log}\nStandardError=append:{log}\n\n\
         [Install]\nWantedBy=default.target\n",
        exe = quote(exe),
        path = quote(&format!("PATH={path}")),
        home = quote(&format!("HOME={home}")),
    )
}

fn install(cli: &Cli, force: bool) -> Result<(), CliError> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or_else(|| anyhow!("$HOME is not set"))?);
    let os = std::env::consts::OS;
    let path = unit_path(os, &home)?;
    if path.exists() && !force {
        return Err(anyhow!(
            "{} already exists; pass --force to overwrite",
            path.display()
        )
        .into());
    }
    let exe = std::env::current_exe().context("locating the bridle binary")?;
    let (exe, home_s) = (exe.to_string_lossy(), home.to_string_lossy());
    let env_path = stable_path(&std::env::var("PATH").unwrap_or_default());
    let log = discovery::bridle_home().join("up.log");
    let log = log.to_string_lossy();
    let (text, load, unload) = if os == "macos" {
        (
            render_plist(&exe, &env_path, &home_s, &log),
            format!("launchctl bootstrap gui/$(id -u) {}", path.display()),
            "launchctl bootout gui/$(id -u)/dev.bridle.up".to_string(),
        )
    } else {
        let user = std::env::var("USER").unwrap_or_else(|_| "$USER".into());
        (
            render_systemd(&exe, &env_path, &home_s, &log),
            format!(
                "systemctl --user daemon-reload && systemctl --user enable --now bridle-up.service\n  (so it runs at boot with nobody logged in:) sudo loginctl enable-linger {user}"
            ),
            "systemctl --user disable --now bridle-up.service".to_string(),
        )
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    let message = format!(
        "wrote {}\nnothing was started; to load it:\n  {load}\nto unload:\n  {unload}\nto stop it starting anything: touch ~/.bridle/no-autostart",
        path.display()
    );
    if cli.json {
        render::print_json(
            &serde_json::json!({"unit": path, "load": load, "unload": unload, "message": message}),
        )?;
    } else {
        println!("{message}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A fake tmux over a state dir: `server` exists once started; `panes` lists "id tag" lines;
    /// every call is appended to `calls`.
    fn fake_tmux(dir: &Path) -> String {
        let script = dir.join("tmux");
        std::fs::write(
            &script,
            r#"#!/bin/sh
d=$(dirname "$0")
echo "$*" >> "$d/calls"
case "$1" in
list-panes) [ -f "$d/server" ] || { echo "no server" >&2; exit 1; }; cat "$d/panes" ;;
new-session|new-window) touch "$d/server"; echo "%9"; echo "%9 " >> "$d/panes" ;;
set-option) id="$4"; tag="$6"; sed -i.bak "s/^$id .*/$id $tag/" "$d/panes"; rm -f "$d/panes.bak" ;;
esac
"#,
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("panes"), "").unwrap();
        script.to_string_lossy().into_owned()
    }

    fn calls(dir: &Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    #[test]
    fn tagged_pane_is_reused_and_second_run_is_a_noop() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = fake_tmux(t.path());
        std::fs::write(t.path().join("server"), "").unwrap();
        std::fs::write(t.path().join("panes"), "%1 \n%4 orchestrator\n").unwrap();
        let m = ensure_orchestrator(home.path(), &bin, "cmd", None).unwrap();
        assert!(m.contains("already running in pane %4"), "{m}");
        assert_eq!(calls(t.path()).len(), 1);
    }

    #[test]
    fn no_server_creates_a_session_and_tags_then_second_run_is_a_noop() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = fake_tmux(t.path());
        let m = ensure_orchestrator(home.path(), &bin, "cmd", None).unwrap();
        assert!(m.contains("started"), "{m}");
        let c = calls(t.path());
        assert!(
            c.iter().any(|l| l.starts_with("new-session -d -s bridle")),
            "{c:?}"
        );
        assert!(
            c.iter()
                .any(|l| l == "set-option -p -t %9 @bridle orchestrator"),
            "{c:?}"
        );
        let m = ensure_orchestrator(home.path(), &bin, "cmd", None).unwrap();
        assert!(m.contains("already running"), "{m}");
        assert_eq!(
            calls(t.path())
                .iter()
                .filter(|l| l.starts_with("new-"))
                .count(),
            1
        );
    }

    #[test]
    fn server_without_tag_adds_a_window() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = fake_tmux(t.path());
        std::fs::write(t.path().join("server"), "").unwrap();
        std::fs::write(t.path().join("panes"), "%1 \n").unwrap();
        ensure_orchestrator(home.path(), &bin, "cmd", None).unwrap();
        assert!(
            calls(t.path())
                .iter()
                .any(|l| l.starts_with("new-window -d"))
        );
        let c = calls(t.path());
        assert!(c.iter().any(|l| l == "send-keys -t %9 cmd Enter"), "{c:?}");
        assert!(c.iter().all(|l| !l.ends_with(" cmd")), "{c:?}");
    }

    #[test]
    fn kill_switch_starts_nothing() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join("no-autostart"), "").unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = fake_tmux(t.path());
        let m = ensure_orchestrator(home.path(), &bin, "cmd", None).unwrap();
        assert!(m.contains("no-autostart"), "{m}");
        assert!(calls(t.path()).is_empty());
    }

    #[test]
    fn the_command_names_the_home_project_when_enrolled() {
        let enrolled = |toml: &str| toml::from_str::<MachineMap>(toml).unwrap();
        let m = enrolled(
            "[machine]\nname = \"vesta\"\n[projects]\nvesta-home = { machine = \"vesta\", port = 7500 }\n",
        );
        let (cmd, note) = orchestrator_command("/bin/bridle", &m);
        assert_eq!(
            cmd,
            "'/bin/bridle' session orchestrator --project 'vesta-home'"
        );
        assert_eq!(note, "project vesta-home");
        // Another machine's home, or none, falls back to today's command and says so.
        for toml in [
            "[machine]\nname = \"vesta\"\n[projects]\nvesta-home = { machine = \"dalek\", port = 1 }\n",
            "[machine]\nname = \"vesta\"\n",
            "",
        ] {
            let (cmd, note) = orchestrator_command("/bin/bridle", &enrolled(toml));
            assert_eq!(cmd, "'/bin/bridle' session orchestrator");
            assert!(note.contains("no <host>-home"), "{note}");
        }
    }

    #[test]
    fn pane_starts_in_the_home_repo() {
        let home = tempfile::tempdir().unwrap();
        let t = tempfile::tempdir().unwrap();
        let bin = fake_tmux(t.path());
        ensure_orchestrator(home.path(), &bin, "cmd", Some(Path::new("/r/home"))).unwrap();
        let c = calls(t.path());
        assert!(
            c.iter()
                .any(|l| l.starts_with("new-session -d -s bridle") && l.contains("-c /r/home")),
            "{c:?}"
        );
        let info = |p: &str, r: &str| {
            serde_json::from_value::<bridle_api::types::DaemonInfo>(serde_json::json!(
                {"project": p, "repo": r, "pid": 1, "url": "", "workspace": "",
                 "started_at": "2026-01-01T00:00:00Z", "version": "t"}
            ))
            .unwrap()
        };
        let reg = [info("x", "/r/x"), info("v-home", "/r/home")];
        let (h, c) = (Path::new("/nonexistent"), Path::new("/nonexistent"));
        assert_eq!(
            command_project("'b' session orchestrator --project 'v-home'"),
            Some("v-home")
        );
        assert_eq!(command_project("'b' session orchestrator"), None);
        assert_eq!(
            lookup_repo("v-home", &reg, h, c),
            Some(PathBuf::from("/r/home"))
        );
        assert_eq!(lookup_repo("nope", &reg, h, c), None);
    }

    #[test]
    fn repo_is_found_from_the_installed_unit_when_no_daemon_runs() {
        let d = tempfile::tempdir().unwrap();
        let units = d.path().join(".config/systemd/user");
        std::fs::create_dir_all(&units).unwrap();
        std::fs::write(
            units.join("bridle-v-home.service"),
            "[Service]\nWorkingDirectory=\"/srv/v-home\"\n",
        )
        .unwrap();
        let agents = d.path().join("Library/LaunchAgents");
        std::fs::create_dir_all(&agents).unwrap();
        std::fs::write(
            agents.join("dev.bridle.m-home.plist"),
            "<key>WorkingDirectory</key>\n  <string>/Users/a &amp; b/m-home</string>",
        )
        .unwrap();
        let (h, c) = (d.path(), &d.path().join(".config"));
        assert_eq!(
            lookup_repo("v-home", &[], h, c),
            Some(PathBuf::from("/srv/v-home"))
        );
        assert_eq!(
            lookup_repo("m-home", &[], h, c),
            Some(PathBuf::from("/Users/a & b/m-home"))
        );
        assert_eq!(lookup_repo("none", &[], h, c), None);
    }

    #[test]
    fn unit_path_drops_per_shell_temp_dirs() {
        let p = stable_path(
            "/usr/bin:/run/user/1000/fnm_multishells/12_3/bin:/tmp/x:/home/u/.cargo/bin:/opt/fnm_multishells/a",
        );
        assert_eq!(p, "/usr/bin:/home/u/.cargo/bin");
    }

    #[test]
    fn units_run_up() {
        assert!(render_systemd("/b/bridle", "/bin", "/h", "/l").contains("ExecStart=/b/bridle up"));
        assert!(render_plist("/b/bridle", "/bin", "/h", "/l").contains("<string>up</string>"));
    }
}
