//! `bridle session orchestrator|advisor`: the command lines, env, tags and files the launch
//! scripts produced. `claude` and `tmux` are stubs on PATH; no real claude, no real orchestrator.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Run {
    out: Output,
    home: tempfile::TempDir,
    /// One argument per line, then a line of the env the stub saw.
    claude: String,
    tmux: String,
}

fn stub(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
}

fn session(args: &[&str], envs: &[(&str, &str)], claude_exit: i32) -> Run {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    // The orchestrator launches only in the machine's home project (br-7ytg): make the
    // `--project` of the run (default `bridle`) that home.
    let project = args
        .iter()
        .position(|a| *a == "--project")
        .and_then(|i| args.get(i + 1))
        .copied()
        .unwrap_or("bridle");
    fs::write(
        home.path().join("config.toml"),
        format!(
            "[machine]\nname = \"t\"\nhome_project = \"{project}\"\n[machines]\nt = \"h\"\n[projects]\n\"{project}\" = {{ machine = \"t\", port = 1 }}\n"
        ),
    )
    .unwrap();
    let rec = bin.path().join("claude.rec");
    let tmux_rec = bin.path().join("tmux.rec");
    stub(
        bin.path(),
        "claude",
        &format!(
            "for a in \"$@\"; do printf '%s\\n' \"$a\"; done > {rec}\n\
             echo \"AS=$BRIDLE_AS PROJECT=$BRIDLE_PROJECT ADVISOR=$BRIDLE_ADVISOR_NAME\" >> {rec}\n\
             exit {claude_exit}",
            rec = rec.display(),
        ),
    );
    stub(
        bin.path(),
        "tmux",
        &format!("echo \"$@\" >> {}", tmux_rec.display()),
    );
    let cwd: PathBuf = tempfile::tempdir().unwrap().keep();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bridle"));
    cmd.args(["session"])
        .args(args)
        .current_dir(cwd)
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("BRIDLE_HOME", home.path())
        .env("BRIDLE_AGENT_ID", "a-test")
        .env("BRIDLE_LAUNCHER_TEST", "1")
        .env("TMUX_PANE", "%9")
        .env_remove("BRIDLE_PROJECT")
        .env_remove("BRIDLE_URL")
        .env_remove("BRIDLE_TOKEN")
        .env_remove("BRIDLE_SESSION_SUFFIX");
    for (k, v) in envs {
        // "CWD" is not an env var: it moves the run into that folder.
        if *k == "CWD" {
            cmd.current_dir(v);
        } else {
            cmd.env(k, v);
        }
    }
    let out = cmd.output().unwrap();
    Run {
        out,
        home,
        claude: fs::read_to_string(&rec).unwrap_or_default(),
        tmux: fs::read_to_string(&tmux_rec).unwrap_or_default(),
    }
}

fn lines(r: &Run) -> Vec<&str> {
    r.claude.lines().collect()
}

#[test]
fn orchestrator_command_line_matches_the_script() {
    let r = session(&["--project", "bridle", "orchestrator"], &[], 0);
    let l = lines(&r);
    assert_eq!(l[0], "--settings");
    assert!(l[1].contains("bridle orchestrator note-session") && l[1].contains("disableWorkflows"));
    assert_eq!(
        &l[2..7],
        [
            "--strict-mcp-config",
            "--name",
            "orch-bridle",
            "--remote-control",
            "orch-bridle"
        ]
    );
    assert_eq!(
        l[7],
        "Run `bridle orchestrator prime orchestrator` and follow what it prints."
    );
    assert_eq!(l[8], "AS=orchestrator PROJECT=bridle ADVISOR=");
    assert!(
        r.tmux.contains("set-option -p -t %9 @bridle orchestrator"),
        "{}",
        r.tmux
    );
    let pid = fs::read_to_string(r.home.path().join("orchestrator.pid")).unwrap();
    assert!(pid.split_whitespace().count() >= 3, "{pid}");
    let exits = fs::read_to_string(r.home.path().join("orchestrator.exits")).unwrap();
    assert!(
        exits.contains("orchestrator claude ended: exit 0"),
        "{exits}"
    );
}

/// Runs the orchestrator launcher with `pid_text` already in `orchestrator.pid`.
fn with_pid_file(pid_text: &str) -> (Output, String) {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join("config.toml"),
        "[machine]\nname = \"t\"\nhome_project = \"bridle\"\n[machines]\nt = \"h\"\n[projects]\n\"bridle\" = { machine = \"t\", port = 1 }\n",
    )
    .unwrap();
    fs::write(home.path().join("orchestrator.pid"), pid_text).unwrap();
    stub(bin.path(), "claude", "exit 0");
    stub(bin.path(), "tmux", "exit 0");
    let out = Command::new(env!("CARGO_BIN_EXE_bridle"))
        .args(["session", "--project", "bridle", "orchestrator"])
        .current_dir(tempfile::tempdir().unwrap().keep())
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("BRIDLE_HOME", home.path())
        .env("BRIDLE_AGENT_ID", "a-test")
        .env("BRIDLE_LAUNCHER_TEST", "1")
        .env("TMUX_PANE", "%9")
        .env_remove("BRIDLE_PROJECT")
        .env_remove("BRIDLE_URL")
        .env_remove("BRIDLE_TOKEN")
        .output()
        .unwrap();
    let after = fs::read_to_string(home.path().join("orchestrator.pid")).unwrap();
    (out, after)
}

#[test]
fn a_live_recorded_orchestrator_is_not_overwritten() {
    let me = std::process::id();
    let start = bridle_daemon::containment::start_epoch(me as i32).unwrap();
    let text = format!("{me} @{start} 1\n");
    let (out, after) = with_pid_file(&text);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(&format!("pid {me}")), "{err}");
    assert_eq!(after, text);
}

#[test]
fn a_dead_or_mismatched_recorded_orchestrator_is_overwritten() {
    let me = std::process::id();
    let start = bridle_daemon::containment::start_epoch(me as i32).unwrap();
    for text in [
        "2000000000 @1700000000 1\n".to_string(),
        format!("{me} @{} 1\n", start - 100_000),
    ] {
        let (out, after) = with_pid_file(&text);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_ne!(after, text);
    }
}

#[test]
fn orchestrator_uses_project_suffix_and_passes_extra_args() {
    let r = session(
        &["--project", "meta-notes", "orchestrator", "--resume", "x"],
        &[("BRIDLE_SESSION_SUFFIX", "nuc")],
        0,
    );
    let l = lines(&r);
    assert_eq!(l[4], "orch-meta-notes-nuc");
    assert_eq!(
        &l[6..10],
        [
            "orch-meta-notes-nuc",
            "--resume",
            "x",
            "Run `bridle orchestrator prime orchestrator` and follow what it prints."
        ]
    );
    assert!(l[10].contains("PROJECT=meta-notes"));
}

#[test]
fn orchestrator_records_a_nonzero_exit() {
    let r = session(&["--project", "p", "orchestrator"], &[], 3);
    assert_eq!(r.out.status.code(), Some(3));
    let exits = fs::read_to_string(r.home.path().join("orchestrator.exits")).unwrap();
    assert!(exits.contains("exit 3"), "{exits}");
}

#[test]
fn advisor_unnamed_signs_and_tags_its_pane() {
    let r = session(&["--project", "p", "advisor"], &[], 0);
    let l = lines(&r);
    assert_eq!(
        &l[3..7],
        ["--name", "advisor-p", "--remote-control", "advisor-p"]
    );
    assert!(l[7].starts_with("Run `bridle orchestrator prime advisor`"));
    assert_eq!(l[8], "AS=advisor PROJECT=p ADVISOR=");
    assert!(r.tmux.contains("@bridle advisor\n"), "{}", r.tmux);
}

#[test]
fn aide_signs_as_aide_and_tags_its_pane() {
    let r = session(&["--project", "p", "aide"], &[], 0);
    let l = lines(&r);
    assert_eq!(&l[3..7], ["--name", "aide-p", "--remote-control", "aide-p"]);
    assert_eq!(
        l[7],
        "Run `bridle orchestrator prime aide` and follow what it prints."
    );
    assert_eq!(l[8], "AS=aide PROJECT=p ADVISOR=");
    assert!(r.tmux.contains("@bridle aide\n"), "{}", r.tmux);
}

#[test]
fn named_advisor_signs_and_tags_its_pane() {
    let r = session(
        &["--project", "p", "advisor", "alice", "--model", "m"],
        &[("BRIDLE_SESSION_SUFFIX", "nuc")],
        0,
    );
    let l = lines(&r);
    assert_eq!(l[4], "advisor-alice-p-nuc");
    assert_eq!(l[7], "--model");
    assert_eq!(l[8], "m");
    assert_eq!(l[10], "AS=advisor PROJECT=p ADVISOR=alice");
    assert!(r.tmux.contains("@bridle advisor-alice"), "{}", r.tmux);
}

/// `bridle advisor start`, with a stub tmux that records its arguments.
fn advisor_start(tmux_env: bool, panes: &str, config: &str, agent: bool) -> (Output, String) {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("config.toml"), config).unwrap();
    let rec = bin.path().join("tmux.rec");
    stub(
        bin.path(),
        "tmux",
        &format!(
            "echo \"$@\" >> {rec}\n[ \"$1\" = list-panes ] && printf '%b' '{panes}'\ncase \"$1\" in new-window|split-window) echo %7;; esac\nexit 0",
            rec = rec.display()
        ),
    );
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bridle"));
    cmd.args(["advisor", "start", "fred"])
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("BRIDLE_HOME", home.path())
        .env("BRIDLE_PROJECT", "bridle")
        .env_remove("BRIDLE_AGENT_ID")
        .env_remove("TMUX");
    if agent {
        cmd.env("BRIDLE_AGENT_ID", "a-test");
    }
    if tmux_env {
        cmd.env("TMUX", "/tmp/tmux-stub,1,0");
    }
    let out = cmd.output().unwrap();
    (out, fs::read_to_string(&rec).unwrap_or_default())
}

#[test]
fn advisor_start_splits_the_orchestrator_window() {
    let (out, tmux) = advisor_start(true, "%1 \\n%4 orchestrator\\n", "", false);
    assert!(out.status.success(), "{out:?}");
    assert!(
        tmux.contains("split-window -d -t %4 -P -F #{pane_id}"),
        "{tmux}"
    );
    assert!(
        tmux.contains("send-keys -t %7 bridle session advisor --project bridle fred Enter"),
        "{tmux}"
    );
}

#[test]
fn advisor_start_window_mode_opens_a_window() {
    let (out, tmux) = advisor_start(
        true,
        "%4 orchestrator\\n",
        "[tmux]\nadvisor_pane = \"window\"\n",
        false,
    );
    assert!(out.status.success(), "{out:?}");
    assert!(tmux.contains("new-window -d -P -F #{pane_id}"), "{tmux}");
    assert!(
        tmux.contains("send-keys -t %7 bridle session advisor --project bridle fred Enter"),
        "{tmux}"
    );
}

#[test]
fn advisor_start_outside_tmux_prints_the_command() {
    let (out, tmux) = advisor_start(false, "", "", false);
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("bridle session advisor --project bridle fred")
    );
    assert_eq!(tmux, "");
}

#[test]
fn advisor_start_refuses_a_worker() {
    let (out, tmux) = advisor_start(true, "", "", true);
    assert!(!out.status.success());
    assert_eq!(tmux, "");
}

#[test]
fn advisor_session_tags_its_pane() {
    let r = session(&["--project", "p", "advisor", "test"], &[], 0);
    // Verify tmux was called with the tag
    assert!(
        r.tmux.contains("set-option -p -t %9 @bridle advisor-test"),
        "{}",
        r.tmux
    );
}

#[test]
fn advisor_session_without_tmux_succeeds() {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let rec = bin.path().join("claude.rec");
    stub(
        bin.path(),
        "claude",
        &format!(
            "for a in \"$@\"; do printf '%s\\n' \"$a\"; done > {rec}\n\
             echo \"AS=$BRIDLE_AS PROJECT=$BRIDLE_PROJECT ADVISOR=$BRIDLE_ADVISOR_NAME\" >> {rec}\n\
             exit 0",
            rec = rec.display()
        ),
    );
    // NO tmux stub - session should succeed anyway since tagging is best-effort
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bridle"));
    cmd.args(["session", "--project", "p", "advisor", "test"])
        .current_dir(tempfile::tempdir().unwrap().keep())
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("BRIDLE_HOME", home.path())
        .env("BRIDLE_AGENT_ID", "a-test")
        .env("BRIDLE_LAUNCHER_TEST", "1")
        // Explicitly remove TMUX_PANE to simulate being outside tmux
        .env_remove("TMUX_PANE")
        .env_remove("BRIDLE_PROJECT")
        .env_remove("BRIDLE_URL")
        .env_remove("BRIDLE_TOKEN")
        .env_remove("BRIDLE_SESSION_SUFFIX");
    let out = cmd.output().unwrap();
    // Session should succeed even without tmux
    assert!(
        out.status.success(),
        "advisor session failed outside tmux: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn session_targets_the_project_of_the_folder_it_runs_in() {
    let ws = tempfile::tempdir().unwrap();
    let clone = ws.path().join("clone");
    fs::create_dir_all(ws.path().join(".bridle")).unwrap();
    fs::create_dir_all(&clone).unwrap();
    fs::write(
        ws.path().join(".bridle/daemon.json"),
        format!(
            r#"{{"project":"other","workspace":"{}","repo":"","url":"http://127.0.0.1:1","pid":1,"started_at":"2026-01-01T00:00:00Z","version":""}}"#,
            ws.path().display()
        ),
    )
    .unwrap();
    let r = session(&["aide"], &[("CWD", clone.to_str().unwrap())], 0);
    assert!(
        r.out.status.success(),
        "{}",
        String::from_utf8_lossy(&r.out.stderr)
    );
    assert!(r.claude.contains("AS=aide PROJECT=other"), "{}", r.claude);
}

#[test]
fn session_outside_any_workspace_refuses_instead_of_defaulting_to_bridle() {
    let r = session(&["aide"], &[], 0);
    assert!(!r.out.status.success());
    assert!(r.claude.is_empty(), "claude must not start: {}", r.claude);
    assert!(String::from_utf8_lossy(&r.out.stderr).contains("--project"));
}

/// A one-shot-per-connection fake daemon that answers every request with `body`.
fn fake_daemon(body: String) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let _ = c.read(&mut buf);
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

fn registered(identity: &str, pid: u32) -> String {
    format!(
        r#"[{{"identity":"{identity}","pid":{pid},"pane":"%3","started_at":"2026-01-01T00:00:00Z","project":"p"}}]"#
    )
}

#[test]
fn a_second_live_session_of_an_identity_is_refused() {
    let url = fake_daemon(registered("aide", std::process::id()));
    let r = session(
        &["--project", "p", "--url", &url, "--token", "t", "aide"],
        &[],
        0,
    );
    assert!(!r.out.status.success());
    assert!(r.claude.is_empty(), "claude must not start: {}", r.claude);
    let err = String::from_utf8_lossy(&r.out.stderr);
    assert!(
        err.contains(&format!("pid {}", std::process::id())),
        "{err}"
    );
    assert!(err.contains("%3"), "{err}");
    assert!(err.contains("bridle session restart aide"), "{err}");
}

#[test]
fn a_registered_session_whose_process_is_gone_does_not_block() {
    // Above any pid the OS hands out, so nothing can be running as it.
    let url = fake_daemon(registered("advisor/alice", 2_000_000_000));
    let r = session(
        &[
            "--project",
            "p",
            "--url",
            &url,
            "--token",
            "t",
            "advisor",
            "alice",
        ],
        &[],
        0,
    );
    assert!(
        r.out.status.success(),
        "{}",
        String::from_utf8_lossy(&r.out.stderr)
    );
    assert!(!r.claude.is_empty());
}

/// A fake daemon with one handover note, for `role=aide` only: any other role has none.
fn handover_daemon() -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let line = req.lines().next().unwrap_or("").to_string();
            let body = if line.contains("/v1/handovers/latest") && line.contains("role=aide ") {
                r#"{"id":"h-0042","role":"aide","project":"p","body":"b","created_at":"2026-01-01T00:00:00Z","created_by":"external:aide"}"#
            } else if line.contains("/v1/handovers/latest") {
                "null"
            } else {
                "[]"
            };
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[test]
fn a_session_prompt_names_the_newest_note_of_its_own_identity() {
    let url = handover_daemon();
    let args = |who: &[&str]| {
        let mut a = vec!["--project", "p", "--url", &url, "--token", "t"];
        a.extend_from_slice(who);
        session(&a, &[], 0)
    };
    let aide = args(&["aide"]);
    assert!(
        aide.claude.contains("bridle handover show h-0042"),
        "{}",
        aide.claude
    );
    let advisor = args(&["advisor", "alice"]);
    assert!(!advisor.claude.is_empty());
    assert!(!advisor.claude.contains("h-0042"), "{}", advisor.claude);
}

/// A fake daemon listing one `aide` session: the old launcher's pid (shared, set once the
/// launcher is spawned) until the tmux stub has typed the relaunch, then a new pid, as if the
/// relaunched session had registered.
fn restart_daemon(old_pid: std::sync::Arc<std::sync::atomic::AtomicU32>, typed: PathBuf) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let old = old_pid.load(std::sync::atomic::Ordering::SeqCst);
            let sent = fs::read_to_string(&typed).is_ok_and(|s| s.contains("send-keys"));
            let pid = if sent { old + 1 } else { old };
            let body = if buf[..n].starts_with(b"POST /v1/handovers") {
                HANDOVER_JSON.to_string()
            } else {
                registered("aide", pid)
            };
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

/// Runs `bridle session restart aide --fresh` against a launcher shell running `launcher_sh`
/// (its child is what restart signals; `{restart}` in it expands to the restart command, for a
/// session that restarts itself). Returns the restart's output and whether the relaunch was typed.
fn restart_run(launcher_sh: &str, self_restart: bool) -> (String, bool) {
    restart_run_as(
        launcher_sh,
        self_restart,
        "session restart aide --fresh",
        None,
    )
}

const HANDOVER_JSON: &str = r#"{"id":"h-0042","role":"aide","project":"p","body":"b","created_at":"2026-01-01T00:00:00Z","created_by":"external:aide"}"#;

/// `restart_run` with the command to run (`tail`, after the global flags) and the `BRIDLE_AS`
/// the session runs under.
fn restart_run_as(
    launcher_sh: &str,
    self_restart: bool,
    tail: &str,
    bridle_as: Option<&str>,
) -> (String, bool) {
    let (text, rec) = restart_run_rec(launcher_sh, self_restart, tail, bridle_as, false);
    (text, rec.is_some())
}

/// `restart_run_as` returning the tmux calls (None when tmux was never called). With `gone`, the
/// session's pane `%3` no longer exists: typing into it fails, and `new-window` makes `%8`.
fn restart_run_rec(
    launcher_sh: &str,
    self_restart: bool,
    tail: &str,
    bridle_as: Option<&str>,
    gone: bool,
) -> (String, Option<String>) {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let typed = bin.path().join("tmux.rec");
    stub(
        bin.path(),
        "tmux",
        // `run-shell -b LINE` is how the detached restart leaves the session: run LINE.
        &format!(
            "echo \"$@\" >> {}; if [ \"$1\" = run-shell ]; then sh -c \"$3\" & fi\n\
             if [ {gone} = 1 ]; then [ \"$1 $3\" = \"send-keys %3\" ] && exit 1; \
             [ \"$1\" = new-window ] && echo %8; fi\nexit 0",
            typed.display(),
            gone = u8::from(gone)
        ),
    );
    let path = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let old = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let url = restart_daemon(old.clone(), typed.clone());
    let exe = env!("CARGO_BIN_EXE_bridle");
    let restart = format!("{exe} --project p --url {url} --token t {tail}");
    let envs = |c: &mut Command| {
        c.env("PATH", &path)
            .env("BRIDLE_HOME", home.path())
            .env("BRIDLE_LAUNCHER_TEST", "1")
            .env("TMUX_PANE", "%9")
            .env("BRIDLE_STOP_WAIT_SECS", "1")
            .env("BRIDLE_RESTART_REGISTER_SECS", "10")
            .env_remove("BRIDLE_AGENT_ID")
            .env_remove("BRIDLE_AS");
        if let Some(a) = bridle_as {
            c.env("BRIDLE_AS", a);
        }
    };
    let mut launcher = Command::new("sh");
    launcher
        .args(["-c", &launcher_sh.replace("{restart}", &restart)])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    envs(&mut launcher);
    let mut launcher = launcher.spawn().unwrap();
    old.store(launcher.id(), std::sync::atomic::Ordering::SeqCst);
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        // Reaps the launcher so a dead one is not a zombie `kill -0` still finds.
        let _ = launcher.wait();
        let _ = tx.send(());
        launcher
    });
    let text = if self_restart {
        let log = home.path().join("restart-aide.log");
        let t0 = std::time::Instant::now();
        loop {
            let s = fs::read_to_string(&log).unwrap_or_default();
            if s.contains("restarted") || s.contains("did not") || s.contains("still running") {
                break s;
            }
            assert!(t0.elapsed().as_secs() < 60, "no restart log: {s}");
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    } else {
        let mut cmd = Command::new(exe);
        cmd.args(["--project", "p", "--url", &url, "--token", "t"])
            .args(tail.split_whitespace());
        envs(&mut cmd);
        let out = cmd.output().unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    let died = rx.try_recv().is_ok();
    // An unkillable launcher is still running: kill it by pid so the test leaves nothing behind.
    if !died {
        let _ = Command::new("kill")
            .args([
                "-KILL",
                &old.load(std::sync::atomic::Ordering::SeqCst).to_string(),
            ])
            .status();
    }
    let _ = waiter.join();
    (text, fs::read_to_string(&typed).ok())
}

#[test]
fn restart_stops_the_old_launcher_and_waits_for_the_new_one_to_register() {
    let (text, typed) = restart_run("sleep 60; :", false);
    assert!(text.contains("restarted aide in pane %3"), "{text}");
    assert!(typed);
}

#[test]
fn restart_with_the_pane_gone_opens_a_shell_window_then_types_into_it() {
    let (text, rec) = restart_run_rec(
        "sleep 60; :",
        false,
        "session restart aide --fresh",
        None,
        true,
    );
    let rec = rec.unwrap_or_default();
    assert!(
        text.contains("restarted aide in a new tmux window"),
        "{text}"
    );
    let new_window = rec
        .lines()
        .position(|l| l.starts_with("new-window -d -P"))
        .expect(&rec);
    let typed = rec
        .lines()
        .position(|l| l.starts_with("send-keys -t %8 "))
        .expect(&rec);
    assert!(new_window < typed, "{rec}");
    assert!(
        !rec.lines()
            .any(|l| l.starts_with("new-window") && l.contains("session")),
        "the window must be a bare shell: {rec}"
    );
}

#[test]
fn restart_fails_without_typing_when_the_launcher_will_not_die() {
    // Killing the child just starts another: the launcher itself never exits.
    let (text, typed) = restart_run("while :; do sleep 60; done", false);
    assert!(text.contains("still running"), "{text}");
    assert!(!text.contains("restarted"), "{text}");
    assert!(!typed, "the relaunch must not be typed into a live session");
}

#[test]
fn a_session_can_restart_itself() {
    // The restart runs as the launcher's child, so stopping the session kills its caller.
    let (text, typed) = restart_run("{restart}; sleep 60; :", true);
    assert!(text.contains("restarted aide in pane %3"), "{text}");
    assert!(typed);
}

/// A fake daemon that records each request line and answers the handover routes.
fn recording_daemon() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let line = req.lines().next().unwrap_or("").to_string();
            let body = if line.starts_with("POST /v1/handovers") {
                HANDOVER_JSON
            } else if line.starts_with("POST /v1/orchestrator/handover") {
                r#"{"marked_at":"2026-01-01T00:00:00Z"}"#
            } else {
                "[]"
            };
            log.lock().unwrap().push(line);
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, seen)
}

/// Runs `bridle <args>` with a note on disk against the recording daemon; returns stderr and
/// the request lines the daemon saw.
fn handover_run(envs: &[(&str, &str)], args: &[&str]) -> (String, Vec<String>) {
    let (url, seen) = recording_daemon();
    let home = tempfile::tempdir().unwrap();
    let note = home.path().join("note.md");
    fs::write(&note, "state").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_bridle"))
        .args(["--project", "p", "--url", &url, "--token", "t"])
        .args(args)
        .args(if args.contains(&"write") {
            vec!["--file", note.to_str().unwrap()]
        } else {
            vec![]
        })
        .env("BRIDLE_HOME", home.path())
        .env_remove("BRIDLE_AS")
        .env_remove("BRIDLE_AGENT_ID")
        .envs(envs.iter().copied())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let seen = seen.lock().unwrap().clone();
    (String::from_utf8_lossy(&out.stderr).into_owned(), seen)
}

fn posted(seen: &[String], path: &str) -> bool {
    seen.iter().any(|l| l.starts_with(&format!("POST {path}")))
}

#[test]
fn handover_write_by_the_orchestrator_signals_its_relaunch() {
    let (_, seen) = handover_run(&[("BRIDLE_AS", "orchestrator")], &["handover", "write"]);
    assert!(posted(&seen, "/v1/handovers"), "{seen:?}");
    assert!(posted(&seen, "/v1/orchestrator/handover"), "{seen:?}");
}

#[test]
fn handover_write_by_a_worker_only_records() {
    let (err, seen) = handover_run(&[("BRIDLE_AGENT_ID", "a-1")], &["handover", "write"]);
    assert!(posted(&seen, "/v1/handovers"), "{seen:?}");
    assert!(!posted(&seen, "/v1/orchestrator/handover"), "{seen:?}");
    assert!(!seen.iter().any(|l| l.contains("/v1/sessions")), "{seen:?}");
    assert!(err.contains("recorded"), "{err}");
}

#[test]
fn handover_write_no_restart_only_records() {
    let (_, seen) = handover_run(
        &[("BRIDLE_AS", "orchestrator")],
        &["handover", "write", "--no-restart"],
    );
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(posted(&seen, "/v1/handovers"), "{seen:?}");
}

#[test]
fn the_deprecated_handover_done_still_works_and_says_so() {
    for args in [
        &["handover", "done"][..],
        &["orchestrator", "handover", "done"][..],
    ] {
        let (err, seen) = handover_run(&[("BRIDLE_AS", "orchestrator")], args);
        assert!(err.contains("deprecated"), "{err}");
        assert!(posted(&seen, "/v1/orchestrator/handover"), "{seen:?}");
    }
}

#[test]
fn handover_write_by_an_aide_restarts_its_own_session() {
    // The write runs as the launcher's child, so the restart must detach to survive it.
    let (text, typed) = restart_run_as(
        "{restart}; sleep 60; :",
        true,
        "handover write --file /dev/null",
        Some("aide"),
    );
    assert!(text.contains("restarted aide in pane %3"), "{text}");
    assert!(typed);
}

const MESSAGE_JSON: &str = r#"{"id":"m-9","from":"external:orchestrator","to":"external:aide","kind":"note","body":"b","reply_to":null,"when":"now","state":"pending","created_at":"2026-01-01T00:00:00Z","written_at":null,"delivered_at":null,"read_at":null}"#;

/// A fake daemon for `session stop`: no note until a message is posted to the session, then one.
/// Records each request line. `waiting` is what it says about the session's waiter; `note_at`
/// is when an existing note was written, with the session last active at `active`. `answers`
/// says whether a request is answered with a note.
#[derive(Default, Clone, Copy)]
struct StopCase {
    no_waiter: bool,
    silent: bool,
    note_at: Option<&'static str>,
    active: Option<&'static str>,
}

fn stop_daemon(
    identity: &str,
    pid: u32,
    case: StopCase,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log = seen.clone();
    let mut sessions = registered(identity, pid);
    if let Some(a) = case.active {
        sessions = sessions.replace(
            r#""project":"p""#,
            &format!(r#""project":"p","last_activity":"{a}""#),
        );
    }
    let identity = identity.to_string();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut buf = [0u8; 8192];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let line = req.lines().next().unwrap_or("").to_string();
            let asked = req.contains("handover note") || {
                let g = log.lock().unwrap();
                g.iter().any(|l| l.starts_with("POST /v1/messages"))
            };
            log.lock().unwrap().push(format!(
                "{line}{}",
                if req.contains("--no-restart") {
                    " [no-restart]"
                } else {
                    ""
                }
            ));
            let body = if line.starts_with("GET /v1/handovers/latest") {
                match case.note_at {
                    Some(at) => format!(
                        r#"{{"id":"h-0089","role":"{identity}","project":"p","body":"b","created_at":"{at}","created_by":"x"}}"#
                    ),
                    None if asked && !case.silent => HANDOVER_JSON.to_string(),
                    None => "null".to_string(),
                }
            } else if line.starts_with("GET /v1/wake/status") {
                format!(r#"{{"waiting":{},"stopped":false}}"#, !case.no_waiter)
            } else if line.starts_with("POST /v1/wake/stop") {
                r#"{"stopped":1}"#.into()
            } else if line.starts_with("POST /v1/orchestrator/hold") {
                r#"{"reason":"session stop","since":"2026-01-01T00:00:00Z"}"#.into()
            } else if line.starts_with("GET /v1/sessions") {
                sessions.clone()
            } else if line.starts_with("POST /v1/messages/m-9/read") {
                MESSAGE_JSON.into()
            } else if line.starts_with("POST /v1/messages") {
                format!("[{MESSAGE_JSON}]")
            } else {
                "{}".into()
            };
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, seen)
}

/// Runs `bridle session stop <who>` against a launcher shell; returns the output and the requests.
fn stop_run(who: &str, identity: &str, pid_file: bool) -> (String, Vec<String>, bool) {
    stop_run_case(who, identity, pid_file, StopCase::default())
}

fn stop_run_case(
    who: &str,
    identity: &str,
    pid_file: bool,
    case: StopCase,
) -> (String, Vec<String>, bool) {
    let bin = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut launcher = Command::new("sh")
        .args(["-c", "sleep 60; :"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = launcher.id();
    // Reaps the launcher so a dead one is not a zombie `kill -0` still finds.
    let (tx, rx) = std::sync::mpsc::channel();
    let reaper = std::thread::spawn(move || {
        let _ = launcher.wait();
        let _ = tx.send(());
    });
    if pid_file {
        fs::write(
            home.path().join("orchestrator.pid"),
            format!("{pid} @0 0\n"),
        )
        .unwrap();
    }
    let (url, seen) = stop_daemon(identity, pid, case);
    let path = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_bridle"))
        .args([
            "--project",
            "p",
            "--url",
            &url,
            "--token",
            "t",
            "session",
            "stop",
            who,
        ])
        .env("PATH", path)
        .env("BRIDLE_HOME", home.path())
        .env("BRIDLE_LAUNCHER_TEST", "1")
        .env("BRIDLE_STOP_WAIT_SECS", "1")
        .env("BRIDLE_HANDOVER_WAIT_SECS", "1")
        .env_remove("BRIDLE_AGENT_ID")
        .env_remove("BRIDLE_AS")
        .output()
        .unwrap();
    let died = rx.try_recv().is_ok();
    // Kill by pid in case it survived, so the test leaves nothing behind.
    let _ = Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
    let _ = reaper.join();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let seen = seen.lock().unwrap().clone();
    (text, seen, died)
}

#[test]
fn session_stop_waits_for_the_note_then_ends_the_session_and_its_waiter() {
    let (text, seen, died) = stop_run("aide", "aide", false);
    assert!(text.contains("stopped aide"), "{text}");
    assert!(text.contains("bridle --project p session aide"), "{text}");
    assert!(died, "{text}");
    let at = |p: &str| seen.iter().position(|l| l.starts_with(p));
    let msg = at("POST /v1/messages").unwrap_or_else(|| panic!("{seen:?}"));
    assert!(seen[msg].contains("[no-restart]"), "{seen:?}");
    assert!(
        msg < at("POST /v1/wake/stop").expect("wake stop"),
        "{seen:?}"
    );
    assert!(at("POST /v1/orchestrator/hold").is_none(), "{seen:?}");
}

#[test]
fn the_handover_request_is_marked_read_once_the_note_is_in() {
    // The inbox is keyed by identity: an unread request would reach the replacement session.
    let (_, seen, _) = stop_run("aide", "aide", false);
    let at = |p: &str| seen.iter().position(|l| l.starts_with(p));
    assert!(
        at("POST /v1/messages ").unwrap() < at("POST /v1/messages/m-9/read").expect("read"),
        "{seen:?}"
    );
}

#[test]
fn stopping_the_orchestrator_holds_it_and_says_how_to_start_it() {
    let (text, seen, died) = stop_run("orchestrator", "orchestrator", true);
    assert!(text.contains("bridle orchestrator release"), "{text}");
    assert!(died, "{text}");
    let at = |p: &str| seen.iter().position(|l| l.starts_with(p));
    assert!(
        at("POST /v1/messages").unwrap() < at("POST /v1/orchestrator/hold").expect("hold"),
        "{seen:?}"
    );
}

#[test]
fn session_stop_uses_an_old_note_with_no_activity_since_without_asking() {
    // The session started 2026-01-01; the note is from the next day, and it was last active
    // seconds after writing it.
    let case = StopCase {
        no_waiter: true,
        note_at: Some("2026-01-02T00:00:00Z"),
        active: Some("2026-01-02T00:00:20Z"),
        ..Default::default()
    };
    let (text, seen, died) = stop_run_case("aide", "aide", false, case);
    assert!(
        text.contains("nothing since its handover note h-0089"),
        "{text}"
    );
    assert!(died, "{text}");
    assert!(
        !seen.iter().any(|l| l.starts_with("POST /v1/messages")),
        "{seen:?}"
    );

    // Active well after the note: it is out of date.
    let case = StopCase {
        active: Some("2026-01-02T01:00:00Z"),
        ..case
    };
    let (text, _, died) = stop_run_case("aide", "aide", false, case);
    assert!(!died && text.contains("no waiter open"), "{text}");
}

#[test]
fn session_stop_with_no_waiter_says_so_at_once() {
    let case = StopCase {
        no_waiter: true,
        ..Default::default()
    };
    let (text, seen, died) = stop_run_case("aide", "aide", false, case);
    assert!(text.contains("no waiter open for aide"), "{text}");
    assert!(!text.contains("waiting\n") && !died, "{text}");
    assert!(
        !seen.iter().any(|l| l.starts_with("POST /v1/messages")),
        "{seen:?}"
    );
}

#[test]
fn session_stop_without_a_note_does_not_suggest_fresh() {
    let case = StopCase {
        silent: true,
        ..Default::default()
    };
    let (text, _, died) = stop_run_case("aide", "aide", false, case);
    assert!(
        text.contains("no handover note after 1s; nothing stopped"),
        "{text}"
    );
    assert!(!text.contains("--fresh") && !died, "{text}");
}
