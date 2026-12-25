//! `bridle session orchestrator|advisor|aide`: starts the role's `claude` session (ticket mrhe).
//! No `exec`: bridle stays as the parent so the pid file can be removed and the exit recorded.

use bridle_daemon::sessions::session_identity;
use std::io::Write as _;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;

use anyhow::Context;
use bridle_api::discovery::bridle_home;

use crate::cli::{Cli, SessionRole};
use crate::error::CliError;

/// promptSuggestionEnabled:false: a greyed suggestion on the input line reads as typed text in a
/// colour-stripped tmux pane (br-sdrw).
/// Lean start (ticket ct8m, docs/spikes/08-lean-context-findings.md): drops bundled skills,
/// workflows and the claude.ai connectors, and denies tools these roles never use.
/// AskUserQuestion: its dialog stalls the session until someone at the terminal answers
/// (br-ev5a). Not
/// disableRemoteControl: the human reaches the session through Remote Control.
const LEAN: &str = r#""promptSuggestionEnabled":false,"disableBundledSkills":true,"disableWorkflows":true,"disableClaudeAiConnectors":true,"disableArtifact":true,"permissions":{"deny":["AskUserQuestion","EnterPlanMode","ExitPlanMode","DesignSync","NotebookEdit","PushNotification","ReportFindings","RemoteTrigger","Artifact","Workflow","Edit(~/.bridle/focus*)","Edit(~/.bridle/config.toml)","Bash(pkill *)","Bash(killall *)","Bash(bridle token *)"]}"#;

/// Focus hours (ticket cvaq): a no-op unless `~/.bridle/config.toml` has `[[focus]]`.
const FOCUS_GATE: &str =
    r#""UserPromptSubmit":[{"hooks":[{"type":"command","command":"bridle focus gate"}]}]"#;

/// The Stop hook records when the agent finishes replying, the other end of the human's reading
/// time (ticket u6w9), reminds once to link the IDs it named (ticket 9dcz) and to keep a waiter
/// open (br-sz22).
const REPLY_HOOK: &str = r#""Stop":[{"hooks":[{"type":"command","command":"bridle focus reply"},{"type":"command","command":"bridle hook link-check","timeout":5},{"type":"command","command":"bridle hook waiter-check","timeout":5}]}]"#;

/// The orchestrator restarts the daemon and stops idle agents itself (its role), which auto mode
/// otherwise refuses (docs/context/auto-mode-blocks.md). `agent rm` is not allowed: removing an
/// agent with its worktree stays with the human. Merged into LEAN's permissions: a second key
/// would replace them.
const ORCHESTRATOR_ALLOW: &str =
    r#""permissions":{"allow":["Bash(bridle daemon restart:*)","Bash(bridle agent stop:*)"],"#;

/// The SessionStart hook records the session id (it changes on /clear). One --settings object:
/// a second would replace it.
fn orchestrator_settings() -> String {
    format!(
        r#"{{"hooks":{{"SessionStart":[{{"hooks":[{{"type":"command","command":"bridle orchestrator note-session"}}]}}],{FOCUS_GATE},{REPLY_HOOK}}},{lean}}}"#,
        lean = LEAN.replace(r#""permissions":{"#, ORCHESTRATOR_ALLOW)
    )
}

/// The advisor's SessionStart hook tells the daemon the Claude session id (it changes on /clear)
/// so it can read the session's context (jttf).
const ADVISOR_NOTE: &str =
    r#""SessionStart":[{"hooks":[{"type":"command","command":"bridle session note"}]}]"#;

fn advisor_settings() -> String {
    format!(r#"{{"hooks":{{{ADVISOR_NOTE},{FOCUS_GATE},{REPLY_HOOK}}},{LEAN}}}"#)
}

// The opening prompts only point at `bridle orchestrator prime`: a long prompt in argv is matched by any
// `pkill -f <pattern>` a worker runs (fx7x).
const ORCHESTRATOR_PROMPT: &str =
    "Run `bridle orchestrator prime orchestrator` and follow what it prints.";

const AIDE_PROMPT: &str = "Run `bridle orchestrator prime aide` and follow what it prints.";

fn advisor_prompt(name: Option<&str>) -> String {
    let base = "Run `bridle orchestrator prime advisor` and follow what it prints. Say hello to the human in one line, then wait.";
    match name {
        Some(n) => format!(
            "You are advisor {n}: first read your unread inbox messages (bridle inbox --json) starting \"For advisor {n}:\" and start from that brief. Then run `bridle orchestrator prime advisor` and follow what it prints. Say hello to the human in one line, then wait."
        ),
        None => base.to_string(),
    }
}

/// 'orch-<project>' or 'advisor[-<name>]-<project>', plus '-<suffix>' when `suffix` is non-empty.
fn session_name(role: &str, name: Option<&str>, project: &str, suffix: &str) -> String {
    let mut s = role.to_string();
    if let Some(n) = name {
        s.push('-');
        s.push_str(n);
    }
    s.push('-');
    s.push_str(project);
    if !suffix.is_empty() {
        s.push('-');
        s.push_str(suffix);
    }
    s
}

/// Merges the workflow layers' hooks (the spawn path's overlay, br-01a4) into a session's
/// `--settings` JSON: per event the arrays concatenate, bridle's own first, so a layer can't
/// drop the focus gate or the reply hook.
fn with_layer_hooks(
    settings: &str,
    layer_hooks: &std::collections::BTreeMap<String, serde_json::Value>,
) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(settings) else {
        return settings.to_string();
    };
    for (event, entries) in layer_hooks {
        let Some(entries) = entries.as_array() else {
            continue;
        };
        if let Some(own) = v["hooks"][event.as_str()].as_array_mut() {
            own.extend(entries.iter().cloned());
        } else {
            v["hooks"][event.as_str()] = serde_json::Value::Array(entries.clone());
        }
    }
    v.to_string()
}

/// The aide's `[startup.aide]` command (br-r8td): a SessionStart hook runs it, and Claude Code adds
/// a SessionStart hook's stdout to the session's context, so the agent has no step to skip.
/// Unchanged settings when the project sets none.
fn with_startup_hook(settings: &str, repo: &std::path::Path) -> String {
    let Ok(config) = bridle_daemon::config::Config::load(repo) else {
        return settings.to_string();
    };
    let Some(sc) = config.startup.get("aide") else {
        return settings.to_string();
    };
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(settings) else {
        return settings.to_string();
    };
    let entry = serde_json::json!({"hooks": [{
        "type": "command",
        "command": "bridle prime aide --startup-only",
        "timeout": sc.timeout.as_secs() + 10,
    }]});
    match v["hooks"]["SessionStart"].as_array_mut() {
        Some(own) => own.push(entry),
        None => v["hooks"]["SessionStart"] = serde_json::Value::Array(vec![entry]),
    }
    v.to_string()
}

/// Adds `autoMode.environment` (br-fc9a) for the project in `repo`, so the human's classifier
/// context follows the workspace instead of the global file. Not written anywhere.
fn with_auto_mode(settings: &str, home: &std::path::Path, repo: &std::path::Path) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(settings) else {
        return settings.to_string();
    };
    v["autoMode"]["environment"] =
        bridle_daemon::config::auto_mode_environment_for(home, repo).into();
    v.to_string()
}

/// The layer hooks for the project in the current directory; none (with a warning) when its
/// config can't be loaded, so a session never fails to start over them.
fn session_layer_hooks() -> std::collections::BTreeMap<String, serde_json::Value> {
    let load = || -> anyhow::Result<_> {
        let repo = std::env::current_dir()?;
        let config = bridle_daemon::config::Config::load(&repo)?;
        Ok(config.layer_hooks(&repo))
    };
    load().unwrap_or_else(|e| {
        tracing::warn!(error = %e, "no layer hooks for this session");
        Default::default()
    })
}

fn claude_args(settings: &str, name: &str, extra: &[String], prompt: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "--settings",
        settings,
        "--strict-mcp-config",
        "--name",
        name,
    ]
    .into_iter()
    .map(String::from)
    .collect();
    a.extend(["--remote-control".into(), name.into()]);
    a.extend(extra.iter().cloned());
    a.push(prompt.into());
    a
}

pub async fn run(cli: &Cli, role: &SessionRole) -> Result<(), CliError> {
    if matches!(role, SessionRole::Note) {
        note(cli).await;
        return Ok(());
    }
    if let SessionRole::List { all_projects } = role {
        return crate::commands::list_sessions(cli, *all_projects).await;
    }
    if let SessionRole::Keep { identifier } = role {
        let client = crate::commands::client_for(cli).await?;
        client.session_keep(&session_identity(identifier)).await?;
        println!("{identifier} will carry on");
        return Ok(());
    }
    if let SessionRole::Stop { identifier } = role {
        return stop(cli, identifier).await;
    }
    if let SessionRole::Restart {
        identifier,
        fresh,
        reason,
        ..
    } = role
    {
        return restart(cli, identifier, *fresh, reason.as_deref()).await;
    }
    // Never under a bridle agent (k6b3): a worker's test run once overwrote the live
    // orchestrator's pid/session files and used its Remote Control name.
    if std::env::var_os("BRIDLE_AGENT_ID").is_some()
        && std::env::var_os("BRIDLE_LAUNCHER_TEST").is_none()
    {
        return Err(anyhow::anyhow!(
            "bridle session: refusing to start under a bridle agent (BRIDLE_AGENT_ID is set). Test \
             with a stub claude on PATH, a temporary BRIDLE_HOME and BRIDLE_LAUNCHER_TEST=1."
        )
        .into());
    }
    // A tools-only clone (hw6c) is not the project's home.
    crate::tools_only::check_here()?;
    let project = crate::project::resolve(cli)?;
    if matches!(role, SessionRole::Orchestrator { .. }) {
        crate::home_project::refuse_launcher(
            Some(&project),
            "bridle session orchestrator --project {home}",
        )?;
    }
    // Start in the project's repo, not the caller's folder: a boot hook or a hand run from
    // elsewhere would otherwise stall on Claude Code's folder-trust prompt (br-8bgg).
    if matches!(role, SessionRole::Orchestrator { .. })
        && let Some(repo) = crate::up::project_repo(&project)
        && repo.is_dir()
    {
        std::env::set_current_dir(&repo)
            .with_context(|| format!("changing to {}", repo.display()))?;
    }
    let suffix = std::env::var("BRIDLE_SESSION_SUFFIX").unwrap_or_default();
    let home = bridle_home();
    let layer_hooks = session_layer_hooks();
    let repo = std::env::current_dir().map_err(anyhow::Error::from)?;
    let code = match role {
        SessionRole::Orchestrator { claude_args: extra } => {
            let name = session_name("orch", None, &project, &suffix);
            let args = claude_args(
                &with_auto_mode(
                    &with_layer_hooks(&orchestrator_settings(), &layer_hooks),
                    &home,
                    &repo,
                ),
                &name,
                extra,
                ORCHESTRATOR_PROMPT,
            );
            orchestrator(&home, &project, &args).await?
        }
        SessionRole::Advisor { args } => {
            let (adv, extra) = match args.split_first() {
                Some((n, rest)) => (Some(n.as_str()), rest),
                None => (None, &[][..]),
            };
            crate::focus::refuse_advisor_if_locked(&home, chrono::Local::now())?;
            refuse_if_running(cli, &advisor_identity(adv), &project).await?;
            let name = session_name("advisor", adv, &project, &suffix);
            let mut prompt = advisor_prompt(adv);
            if let Some(note) = handover_prompt(cli, &advisor_identity(adv)).await {
                prompt = format!("{prompt} {note}");
            }
            let args = claude_args(
                &with_auto_mode(
                    &with_layer_hooks(&advisor_settings(), &layer_hooks),
                    &home,
                    &repo,
                ),
                &name,
                extra,
                &prompt,
            );
            advisor(cli, &project, adv, &args).await?
        }
        SessionRole::Aide { claude_args: extra } => {
            crate::focus::refuse_advisor_if_locked(&home, chrono::Local::now())?;
            refuse_if_running(cli, "aide", &project).await?;
            let name = session_name("aide", None, &project, &suffix);
            let mut prompt = AIDE_PROMPT.to_string();
            if let Some(note) = handover_prompt(cli, "aide").await {
                prompt = format!("{prompt} {note}");
            }
            let args = claude_args(
                &with_auto_mode(
                    &with_startup_hook(&with_layer_hooks(&advisor_settings(), &layer_hooks), &repo),
                    &home,
                    &repo,
                ),
                &name,
                extra,
                &prompt,
            );
            aide(cli, &project, &args).await?
        }
        SessionRole::List { .. }
        | SessionRole::Note
        | SessionRole::Restart { .. }
        | SessionRole::Stop { .. }
        | SessionRole::Keep { .. } => {
            unreachable!("handled above")
        }
    };
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

/// Tags the pane so the daemon's supervisor (or the human) can find it. Best effort.
fn tag_pane(tag: &str) {
    let Ok(pane) = std::env::var("TMUX_PANE") else {
        return;
    };
    let _ = Command::new("tmux")
        .args(["set-option", "-p", "-t", &pane, "@bridle", tag])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// "<pid> @<start epoch> <launch epoch>", which the daemon's supervisor and `bridle mail run`
/// read. The pid is bridle's, which lives exactly as long as claude. The start is read by the
/// daemon's own helper in a fixed zone and locale, so both sides agree whatever their `TZ` is.
fn write_pid_file(path: &Path) -> anyhow::Result<()> {
    let pid = std::process::id();
    let start = bridle_daemon::containment::start_epoch(pid as i32)
        .context("reading this process's start time")?;
    let now = chrono::Utc::now().timestamp();
    std::fs::write(path, format!("{pid} @{start} {now}\n"))
        .with_context(|| format!("writing {}", path.display()))
}

/// Runs claude in the foreground and returns its exit code (128 + signal when killed). SIGINT is
/// left to claude: the terminal sends it to us too, and we outlive it to record the exit.
async fn run_claude(env: &[(&str, &str)], args: &[String]) -> anyhow::Result<i32> {
    let _int = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .context("installing SIGINT handler")?;
    let mut cmd = tokio::process::Command::new("claude");
    cmd.args(args).envs(env.iter().copied());
    let status = cmd.status().await.context("running claude")?;
    Ok(status
        .code()
        .or_else(|| status.signal().map(|s| 128 + s))
        .unwrap_or(1))
}

async fn orchestrator(home: &Path, project: &str, args: &[String]) -> anyhow::Result<i32> {
    std::fs::create_dir_all(home)?;
    let pid_file = home.join("orchestrator.pid");
    // An accidental second launch (an up-arrow recall of the relaunch line) must not overwrite
    // a live session's pid file: the supervisor would see a pid/poll disagreement.
    if let Some(pid) = std::fs::read_to_string(&pid_file)
        .ok()
        .and_then(|t| bridle_daemon::live_recorded_pid(&t))
    {
        anyhow::bail!(
            "bridle session: the orchestrator is already running (pid {pid}, per {}); \
             not starting a second one",
            pid_file.display()
        );
    }
    write_pid_file(&pid_file)?;
    tag_pane("orchestrator");
    let env = [
        ("BRIDLE_AS", crate::token_pair::ORCHESTRATOR),
        ("BRIDLE_PROJECT", project),
        (bridle_api::client::ENV_SENDER_PROJECT, project),
    ];
    let rc = run_claude(&env, args).await?;
    // A killed claude can't restore the pane's terminal modes; left on they make the next
    // session's input fill with focus reports (csfe). Off: focus reporting, bracketed paste,
    // mouse; pop kitty keys.
    print!("\x1b[?1004l\x1b[?2004l\x1b[?1000l\x1b[?1006l\x1b[>4;0m\x1b[<u");
    // Sessions have ended unattended with no trace (fx7x): record when, and how.
    let now = chrono::Utc::now();
    let line = format!(
        "{} {} orchestrator claude ended: {}",
        now.format("%FT%TZ"),
        chrono::Local::now().format("%-I:%M:%S %p %Z"),
        how_ended(rc)
    );
    println!("{line}");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join("orchestrator.exits"))?;
    writeln!(f, "{line}")?;
    Ok(rc)
}

fn how_ended(rc: i32) -> String {
    if rc <= 128 {
        return format!("exit {rc}");
    }
    let sig = rc - 128;
    let name = match sig {
        1 => "HUP".into(),
        2 => "INT".into(),
        3 => "QUIT".into(),
        6 => "ABRT".into(),
        9 => "KILL".into(),
        15 => "TERM".into(),
        n => n.to_string(),
    };
    format!("exit {rc} (SIG{name})")
}

/// Aide is one session per project, signed `external:aide` through `BRIDLE_AS`. It is
/// registered with the daemon like an advisor (context warnings, restart) but keeps no pid file.
async fn aide(cli: &Cli, project: &str, args: &[String]) -> anyhow::Result<i32> {
    let pid = std::process::id().to_string();
    crate::pane::tag_pane("aide");
    register(cli, std::process::id() as i32, "aide", None).await;
    let rc = run_claude(
        &[
            ("BRIDLE_AS", crate::token_pair::AIDE),
            ("BRIDLE_PROJECT", project),
            (bridle_api::client::ENV_SENDER_PROJECT, project),
            ("BRIDLE_SESSION_PID", pid.as_str()),
        ],
        args,
    )
    .await;
    end(cli).await;
    rc
}

async fn advisor(
    cli: &Cli,
    project: &str,
    name: Option<&str>,
    args: &[String],
) -> anyhow::Result<i32> {
    let pid = std::process::id().to_string();
    let mut env = vec![
        ("BRIDLE_AS", crate::token_pair::ADVISOR),
        ("BRIDLE_PROJECT", project),
        (bridle_api::client::ENV_SENDER_PROJECT, project),
        ("BRIDLE_SESSION_PID", pid.as_str()),
    ];
    if let Some(n) = name {
        env.push(("BRIDLE_ADVISOR_NAME", n));
    }
    crate::pane::tag_pane(&match name {
        Some(n) => format!("advisor-{n}"),
        None => "advisor".into(),
    });
    register(
        cli,
        std::process::id() as i32,
        &advisor_identity(name),
        None,
    )
    .await;
    let rc = run_claude(&env, args).await;
    end(cli).await;
    rc
}

/// The daemon's wait for a session call: a daemon that is down or slow never holds a session up.
const DAEMON_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Registers this launcher's session with the daemon, or adds the Claude session id to it.
/// Best effort: every failure is dropped.
async fn register(cli: &Cli, pid: i32, identity: &str, claude_session_id: Option<String>) {
    let Some(pid_start) = process_start(pid) else {
        return;
    };
    let req = bridle_api::types::SessionRegister {
        identity: identity.to_string(),
        pid,
        pid_start,
        pane: std::env::var("TMUX_PANE").ok(),
        claude_session_id,
        project: std::env::var("BRIDLE_PROJECT").ok(),
        machine: hostname(),
    };
    let _ = tokio::time::timeout(DAEMON_WAIT, async {
        crate::commands::client_for(cli)
            .await?
            .session_register(&req)
            .await
            .map_err(CliError::from)
    })
    .await;
}

/// Refuses a second live session of one identity in a project (krz8). A registered session whose
/// process is gone, one on another machine (its pid means nothing here), and a daemon that is
/// down or slow never block: the check is best effort like the registration.
async fn refuse_if_running(cli: &Cli, identity: &str, project: &str) -> Result<(), CliError> {
    let listed = tokio::time::timeout(DAEMON_WAIT, async {
        crate::commands::client_for(cli)
            .await?
            .sessions()
            .await
            .map_err(CliError::from)
    })
    .await;
    let Ok(Ok(sessions)) = listed else {
        return Ok(());
    };
    let here = hostname();
    let running = sessions.iter().find(|s| {
        s.identity == identity
            && s.project.as_deref().is_none_or(|p| p == project)
            && (s.machine.is_none() || s.machine == here)
            && process_start(s.pid).is_some()
    });
    if let Some(s) = running {
        return Err(anyhow::anyhow!(
            "bridle session: {identity} is already running in {project} (pid {}, pane {}, machine {}). \
             To replace it: bridle session restart {identity}",
            s.pid,
            s.pane.as_deref().unwrap_or("none"),
            s.machine.as_deref().unwrap_or("unknown"),
        )
        .into());
    }
    Ok(())
}

async fn end(cli: &Cli) {
    let pid = std::process::id() as i32;
    let _ = tokio::time::timeout(DAEMON_WAIT, async {
        crate::commands::client_for(cli)
            .await?
            .session_end(pid)
            .await
            .map_err(CliError::from)
    })
    .await;
}

/// `bridle session note`, run by claude's SessionStart hook inside an advisor session: the
/// launcher's pid comes in `BRIDLE_SESSION_PID`.
async fn note(cli: &Cli) {
    let Some(pid) = std::env::var("BRIDLE_SESSION_PID")
        .ok()
        .and_then(|p| p.parse::<i32>().ok())
    else {
        return;
    };
    let id = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("session_id")?.as_str().map(String::from));
    let Some(id) = id.filter(|s| !s.is_empty()) else {
        return;
    };
    let identity = if std::env::var("BRIDLE_AS").is_ok_and(|a| a == "aide") {
        "aide".to_string()
    } else {
        advisor_identity(std::env::var("BRIDLE_ADVISOR_NAME").ok().as_deref())
    };
    register(cli, pid, &identity, Some(id)).await;
}

fn advisor_identity(name: Option<&str>) -> String {
    match name {
        Some(n) => format!("advisor/{n}"),
        None => "advisor".into(),
    }
}

fn hostname() -> Option<String> {
    let out = Command::new("hostname").output().ok()?;
    let h = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!h.is_empty()).then_some(h)
}

/// The opening-prompt line pointing at this identity's newest handover note in the project's
/// daemon (the record `bridle handover write` fills). `None` when there is none or the daemon
/// can't be asked: a session still starts.
async fn handover_prompt(cli: &Cli, identity: &str) -> Option<String> {
    let h = tokio::time::timeout(DAEMON_WAIT, async {
        crate::commands::client_for(cli)
            .await
            .ok()?
            .latest_handover(Some(identity))
            .await
            .ok()
            .flatten()
    })
    .await
    .ok()
    .flatten()?;
    Some(format!(
        "Your previous session left a handover note ({}, {}): read it first with `bridle handover show {}`.",
        h.id,
        h.created_at.format("%Y-%m-%d %H:%M UTC"),
        h.id
    ))
}

/// How long `--handover` waits for the session to write its note.
fn handover_wait() -> std::time::Duration {
    let secs = std::env::var("BRIDLE_HANDOVER_WAIT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(600);
    std::time::Duration::from_secs(secs)
}

/// The command that starts the session again.
fn relaunch_command(identity: &str, project: Option<&str>) -> String {
    let mut c = String::from("bridle");
    if let Some(p) = project {
        c.push_str(&format!(" --project {p}"));
    }
    if identity == "aide" {
        c.push_str(" session aide");
        return c;
    }
    c.push_str(" session advisor");
    if let Some(n) = identity.strip_prefix("advisor/") {
        c.push(' ');
        c.push_str(n);
    }
    c
}

/// `bridle session restart`: stop the session's claude and start the launcher again in its tmux
/// pane. A handover asks the session to write a note first. Restarting with no handover is
/// the human's choice: refused for a session or agent (BRIDLE_AS / BRIDLE_AGENT_ID).
async fn restart(
    cli: &Cli,
    identifier: &str,
    fresh: bool,
    reason: Option<&str>,
) -> Result<(), CliError> {
    let test = std::env::var_os("BRIDLE_LAUNCHER_TEST").is_some();
    // `bridle handover write` re-runs this for the session's own restart, after its note.
    let own = std::env::var_os(OWN_RESTART_ENV).is_some();
    if std::env::var_os("BRIDLE_AGENT_ID").is_some() && !test && !own {
        return Err(anyhow::anyhow!(
            "bridle session restart: refusing under a bridle agent (BRIDLE_AGENT_ID is set)"
        )
        .into());
    }
    if fresh && std::env::var_os("BRIDLE_AS").is_some() && !own {
        return Err(anyhow::anyhow!(
            "bridle session restart --fresh is the human's choice: run it from your own terminal"
        )
        .into());
    }
    restart_session(cli, identifier, fresh, reason).await
}

/// The handover request: why (a scheduled restart's reason sentence), then the instructions for
/// the session's role (`bridle_daemon::handover`: standard text, role part, project override).
fn handover_request(
    repo: &std::path::Path,
    identity: &str,
    reason: Option<&str>,
    stopping: bool,
) -> String {
    // Only a scheduled restart (it has a reason) falls back to `--fresh`, so only it needs
    // declining (br-2tsp).
    let decline = match reason {
        Some(_) => format!(
            " and run `bridle session keep {identity}`, which cancels this restart until its next \
             scheduled time"
        ),
        None => String::new(),
    };
    let (why, after) = if stopping {
        (
            "The human is stopping this session until it is started again.",
            "Record it with `bridle handover write --no-restart --file -` (no restart: the session \
             is ended for you). Say nothing more once it is written."
                .to_string(),
        )
    } else {
        (
            "The human is restarting this session.",
            format!(
                "Before you write it (writing it restarts you), tell the human in this \
                 conversation that you are about to restart and to copy anything they are typing. \
                 If they have typed in the last hour, write it only when they say go or after 10 \
                 minutes with no answer; if they say keep going, don't write it{decline}. At the \
                 hard context limit, or with no human in the conversation, don't wait. Say nothing \
                 more once it is written; the restart follows when the note is recorded."
            ),
        )
    };
    format!(
        "{}\n\n{}\n\n{after}",
        reason.unwrap_or(why),
        bridle_daemon::handover::instructions_for_repo(
            repo,
            bridle_daemon::handover::role_of(identity)
        )
    )
}

/// Set on the detached restart a session starts for itself after writing its handover note.
const OWN_RESTART_ENV: &str = "BRIDLE_RESTART_OWN";

/// The identity of the interactive session this process runs under (`BRIDLE_AS` aide or
/// advisor), if any.
pub fn own_session_identity() -> Option<String> {
    match std::env::var("BRIDLE_AS").ok()?.as_str() {
        "aide" => Some("aide".into()),
        "advisor" => Some(advisor_identity(
            std::env::var("BRIDLE_ADVISOR_NAME").ok().as_deref(),
        )),
        _ => None,
    }
}

/// `bridle handover write` by an interactive session: its note is recorded, so restart it with
/// the same code `session restart --fresh` uses (detached, since this runs inside the session).
pub async fn restart_own_session(cli: &Cli, identity: &str) -> Result<(), CliError> {
    restart_session(cli, identity, true, None).await
}

async fn restart_session(
    cli: &Cli,
    identifier: &str,
    fresh: bool,
    reason: Option<&str>,
) -> Result<(), CliError> {
    let client = crate::commands::client_for(cli).await?;
    let sessions = client.sessions().await?;
    let wanted = session_identity(identifier);
    let info = sessions
        .iter()
        .find(|s| s.identity == wanted)
        .ok_or_else(|| anyhow::anyhow!("no running session {wanted:?} (see `bridle status`)"))?;
    if std::env::var_os("BRIDLE_RESTART_DETACHED").is_none() && is_descendant_of(info.pid) {
        return detach_restart(cli, &info.identity, fresh);
    }
    if !fresh {
        obtain_handover(&client, &info.identity, reason, false, None).await?;
    }
    stop_session(info.pid).await?;
    let cmd = relaunch_command(&info.identity, info.project.as_deref());
    match &info.pane {
        Some(pane) => {
            // The pane closes with the session when its window ran the launcher as the pane's own
            // command; then (or when typing fails) relaunch in a new window of the same server.
            let typed = Command::new("tmux")
                .args(["send-keys", "-t", pane, &cmd, "Enter"])
                .status()
                .is_ok_and(|s| s.success());
            let (ok, where_) = if typed {
                (true, format!("pane {pane}"))
            } else {
                // A shell window first, then the command typed into it (rule tmux-shell-first):
                // a window running the launcher itself would close with the session again.
                let name = info.identity.replace('/', "-");
                let w = Command::new("tmux")
                    .args(["new-window", "-d", "-P", "-F", "#{pane_id}", "-n", &name])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .is_some_and(|new| {
                        Command::new("tmux")
                            .args(["send-keys", "-t", &new, &cmd, "Enter"])
                            .status()
                            .is_ok_and(|s| s.success())
                    });
                (w, "a new tmux window".to_string())
            };
            if ok {
                wait_registered(&client, &info.identity, info.pid).await?;
                println!("restarted {} in {where_}", info.identity);
            } else {
                println!("pane {pane} is gone; run in a terminal: {cmd}");
            }
        }
        None => println!(
            "{} had no tmux pane; run in a terminal: {cmd}",
            info.identity
        ),
    }
    Ok(())
}

/// Asks `identity`'s running session for a handover note and waits for it (a note written just
/// before counts). With `stopping` the request says to record it with `--no-restart`, since the
/// session is to end, not restart; then a note with no activity since it also counts, and a
/// session that can't hear the request fails at once. `session` is its registration (the
/// orchestrator has none).
async fn obtain_handover(
    client: &bridle_api::Client,
    identity: &str,
    reason: Option<&str>,
    stopping: bool,
    session: Option<&bridle_api::types::SessionInfo>,
) -> Result<(), CliError> {
    let newest = || async {
        client
            .latest_handover(Some(identity))
            .await
            .map(|h| h.map(|h| h.id))
    };
    // A note written just before the request (the session saw its context filling up) counts,
    // so the session isn't asked twice.
    let latest = client.latest_handover(Some(identity)).await?;
    let before = latest.as_ref().map(|h| h.id.clone());
    if let Some(h) = latest {
        if is_recent_note(h.created_at, chrono::Utc::now()) {
            println!("{identity} wrote a handover note just now; using it");
            return Ok(());
        }
        if session.is_some_and(|s| is_idle_since(s, h.created_at)) {
            println!(
                "{identity} has done nothing since its handover note {}; using it",
                h.id
            );
            return Ok(());
        }
    }
    if stopping && cannot_hear(client, identity, session).await {
        return Err(anyhow::anyhow!(
            "no waiter open for {identity}, so it would not see a request for a handover note; \
             nothing stopped. In its pane, have it run `bridle handover write --no-restart \
             --file -`, then run this again"
        )
        .into());
    }
    let repo = std::env::current_dir().map_err(anyhow::Error::from)?;
    let body = handover_request(&repo, identity, reason, stopping);
    let asked = client
        .send(&bridle_api::SendRequest {
            to: Some(format!("external:{identity}")),
            body,
            kind: bridle_api::MessageKind::Note,
            when: bridle_api::When::Now,
            reply_to: None,
            task: None,
        })
        .await?;
    println!("asked {identity} to write a handover note; waiting");
    let deadline = std::time::Instant::now() + handover_wait();
    while newest().await? == before {
        if std::time::Instant::now() >= deadline {
            // Only `session restart` has --fresh.
            let outcome = if stopping {
                "stopped"
            } else {
                "restarted. Use --fresh to restart with no context"
            };
            return Err(anyhow::anyhow!(
                "no handover note after {}s; nothing {outcome}",
                handover_wait().as_secs(),
            )
            .into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    // The inbox is keyed by identity, not session: an unread request would reach the replacement
    // session and make it write another note and restart again. Its note is in, so drop it.
    // Whichever came first (the note or this request), it is dropped here. A failure is said
    // aloud and retried once: silently leaving it unread is how the replacement got it (br-p3vy).
    for m in asked {
        if client.mark_read(&m.id).await.is_err() {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            if let Err(e) = client.mark_read(&m.id).await {
                eprintln!(
                    "warning: could not mark the handover request {} read ({e}); the replacement session may receive it",
                    m.id
                );
            }
        }
    }
    Ok(())
}

/// `bridle session stop <role>[/<name>]`: a handover note first, then the session ends and
/// stays stopped (the tmux shell window stays open). The orchestrator is also held, so the
/// supervisor does not relaunch it. Refused under a bridle agent, like restart.
pub async fn stop(cli: &Cli, identifier: &str) -> Result<(), CliError> {
    if std::env::var_os("BRIDLE_AGENT_ID").is_some()
        && std::env::var_os("BRIDLE_LAUNCHER_TEST").is_none()
    {
        return Err(anyhow::anyhow!(
            "bridle session stop: refusing under a bridle agent (BRIDLE_AGENT_ID is set)"
        )
        .into());
    }
    let client = crate::commands::client_for(cli).await?;
    let (identity, pid, start_cmd, session) = if identifier == "orchestrator" {
        let file = bridle_home().join("orchestrator.pid");
        let pid = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| t.split_whitespace().next()?.parse::<i32>().ok())
            .filter(|p| pid_alive(*p))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "the orchestrator is not running (no live pid in {})",
                    file.display()
                )
            })?;
        (
            "orchestrator".to_string(),
            pid,
            "bridle orchestrator release".to_string(),
            None,
        )
    } else {
        let wanted = session_identity(identifier);
        let info = client
            .sessions()
            .await?
            .into_iter()
            .find(|s| s.identity == wanted)
            .ok_or_else(|| {
                anyhow::anyhow!("no running session {wanted:?} (see `bridle status`)")
            })?;
        let cmd = relaunch_command(&info.identity, info.project.as_deref());
        (info.identity.clone(), info.pid, cmd, Some(info))
    };
    if is_descendant_of(pid) {
        return Err(anyhow::anyhow!(
            "bridle session stop: run it from another terminal; it would end the session it runs in"
        )
        .into());
    }
    obtain_handover(&client, &identity, None, true, session.as_ref()).await?;
    if identity == "orchestrator" {
        client
            .orchestrator_hold(Some("session stop".into()))
            .await?;
    }
    stop_session(pid).await?;
    // The waiter goes through the daemon, never a signal (rule no-kill-by-name).
    let ended = client
        .stop_wake(&bridle_api::StopWakeRequest {
            principal: Some(format!("external:{identity}")),
            session: None,
        })
        .await
        .map(|r| r.stopped)
        .unwrap_or(0);
    println!(
        "stopped {identity} after its handover note (ended {ended} waiting wake); messages wait in \
         its inbox. Start it again with: {start_cmd}"
    );
    Ok(())
}

/// A handover note newer than this at the time of the request counts as the answer to it.
const RECENT_NOTE: chrono::Duration = chrono::Duration::seconds(120);

fn is_recent_note(
    created_at: chrono::DateTime<chrono::Utc>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    now - created_at < RECENT_NOTE
}

/// Whether `session` wrote nothing more after its note at `note`: the note is its own (not an
/// earlier session's) and its last context update is no later than the short reply that follows
/// writing one. Unknown activity is not idle.
fn is_idle_since(
    session: &bridle_api::types::SessionInfo,
    note: chrono::DateTime<chrono::Utc>,
) -> bool {
    note >= session.started_at
        && session
            .last_activity
            .is_some_and(|a| a - note < RECENT_NOTE)
}

/// Whether a message to `identity` would go unheard: no waiter is open and it isn't busy (a
/// session mid-turn has none until it ends the turn and starts one again). A daemon that can't
/// say counts as heard, so the request is still sent.
async fn cannot_hear(
    client: &bridle_api::Client,
    identity: &str,
    session: Option<&bridle_api::types::SessionInfo>,
) -> bool {
    let busy = session
        .and_then(|s| s.last_activity)
        .is_some_and(|a| chrono::Utc::now() - a < RECENT_NOTE);
    // The orchestrator's one waiter may be held by another project's daemon.
    let elsewhere = identity == "orchestrator"
        && bridle_daemon::wake::orchestrator_waiter(&bridle_home()).is_some();
    if busy || elsewhere {
        return false;
    }
    let query = bridle_api::types::WakeStatusQuery {
        principal: format!("external:{identity}"),
        session: None,
    };
    client.wake_status(&query).await.is_ok_and(|s| !s.waiting)
}

/// Seconds to wait after SIGTERM, and again after SIGKILL, for the launcher to exit.
fn stop_wait_secs() -> u64 {
    std::env::var("BRIDLE_STOP_WAIT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20)
}

fn pid_alive(pid: i32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

async fn wait_gone(pid: i32, secs: u64) -> bool {
    for _ in 0..secs * 2 {
        if !pid_alive(pid) {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    !pid_alive(pid)
}

/// Stops the launcher: SIGTERM to its children (claude), wait for the launcher to exit so the
/// pane is back at its shell, then SIGKILL to those same children, then fail. Only this pid's
/// own children, never by name (no-kill-by-name). Never returns Ok while the launcher lives:
/// the relaunch is typed into the pane, and a live session would take it as a prompt.
async fn stop_session(pid: i32) -> Result<(), CliError> {
    let kids_of = || {
        Command::new("pgrep")
            .args(["-P", &pid.to_string()])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let wait = stop_wait_secs();
    for sig in ["-TERM", "-KILL"] {
        for kid in kids_of().split_whitespace() {
            let _ = Command::new("kill").args([sig, kid]).status();
        }
        if wait_gone(pid, wait).await {
            return Ok(());
        }
    }
    Err(anyhow::anyhow!(
        "session launcher pid {pid} is still running after SIGTERM and SIGKILL to its children; \
         nothing typed into its pane"
    )
    .into())
}

/// Waits for a session of `identity` with a pid other than `old` to register.
async fn wait_registered(
    client: &bridle_api::Client,
    identity: &str,
    old: i32,
) -> Result<(), CliError> {
    let secs: u64 = std::env::var("BRIDLE_RESTART_REGISTER_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        let up = client
            .sessions()
            .await
            .is_ok_and(|v| v.iter().any(|s| s.identity == identity && s.pid != old));
        if up {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(anyhow::anyhow!(
                "the relaunch was typed but {identity} did not register within {secs}s; \
                 check its pane"
            )
            .into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

/// Whether this process is `pid` or runs under it, so stopping `pid` would kill the restart.
fn is_descendant_of(pid: i32) -> bool {
    let mut cur = std::process::id() as i32;
    for _ in 0..64 {
        if cur == pid {
            return true;
        }
        let out = Command::new("ps")
            .args(["-o", "ppid=", "-p", &cur.to_string()])
            .output()
            .ok();
        match out.and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<i32>()
                .ok()
        }) {
            Some(p) if p > 1 => cur = p,
            _ => return false,
        }
    }
    false
}

/// Single-quotes `s` for `sh`.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The shell line the detached restart runs: `session restart <identity>` itself, not this
/// command's arguments (those may be a `handover write` whose note is on a stdin the child does
/// not have), with its output in `log`.
fn detached_restart_line(exe: &Path, cli: &Cli, identity: &str, fresh: bool, log: &Path) -> String {
    let mut words = vec![
        "env".to_string(),
        "BRIDLE_RESTART_DETACHED=1".into(),
        format!("{OWN_RESTART_ENV}=1"),
        exe.display().to_string(),
    ];
    for (flag, v) in [
        ("--url", &cli.url),
        ("--project", &cli.project),
        ("--token", &cli.token),
    ] {
        if let Some(v) = v {
            words.push(flag.into());
            words.push(v.clone());
        }
    }
    words.extend(["session".into(), "restart".into(), identity.into()]);
    words.push(if fresh { "--fresh" } else { "--handover" }.into());
    let cmd: Vec<String> = words.iter().map(|w| sh_quote(w)).collect();
    format!(
        "{} </dev/null >{} 2>&1",
        cmd.join(" "),
        sh_quote(&log.display().to_string())
    )
}

/// Re-runs this command outside the session, so stopping the session does not kill the restart.
/// A process group is not enough: the restarter would still be claude's descendant and goes
/// with it. `tmux run-shell -b` starts it from the tmux server instead; with no tmux it falls
/// back to its own process group. Output goes to `~/.bridle/restart-<identity>.log`.
fn detach_restart(cli: &Cli, identity: &str, fresh: bool) -> Result<(), CliError> {
    use std::os::unix::process::CommandExt;
    let log = bridle_home().join(format!("restart-{}.log", identity.replace('/', "-")));
    let exe = std::env::current_exe().context("finding bridle")?;
    let line = detached_restart_line(&exe, cli, identity, fresh, &log);
    let via_tmux = Command::new("tmux")
        .args(["run-shell", "-b", &line])
        .status()
        .is_ok_and(|s| s.success());
    if !via_tmux {
        Command::new("sh")
            .args(["-c", &line])
            .process_group(0)
            .stdin(std::process::Stdio::null())
            .spawn()
            .context("spawning the detached restart")?;
    }
    println!(
        "restarting {identity} from outside the session; progress in {}",
        log.display()
    );
    Ok(())
}

/// `ps` lstart of `pid`, the identity check the daemon uses for processes.
fn process_start(pid: i32) -> Option<String> {
    let out = Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aide_gets_a_session_start_hook_only_when_a_startup_command_is_set() {
        let d = tempfile::tempdir().unwrap();
        let base = advisor_settings();
        assert_eq!(
            with_startup_hook(&base, d.path()),
            base,
            "no config: unchanged"
        );
        std::fs::create_dir_all(d.path().join(".bridle")).unwrap();
        std::fs::write(
            d.path().join(".bridle/config.toml"),
            "[startup.aide]\ncommand = \"x\"\ntimeout_secs = 5\n",
        )
        .unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&with_startup_hook(&base, d.path())).unwrap();
        let hooks = v["hooks"]["SessionStart"].as_array().unwrap();
        assert_eq!(hooks.len(), 2, "next to the session-note hook");
        assert_eq!(
            hooks[1]["hooks"][0]["command"],
            "bridle prime aide --startup-only"
        );
        assert_eq!(hooks[1]["hooks"][0]["timeout"], 15);
    }

    #[test]
    fn a_note_under_120_seconds_old_counts_as_the_answer() {
        let now = chrono::Utc::now();
        let ago = |s| now - chrono::Duration::seconds(s);
        assert!(is_recent_note(ago(5), now));
        assert!(is_recent_note(ago(119), now));
        assert!(!is_recent_note(ago(120), now));
        assert!(!is_recent_note(ago(3600), now));
    }

    #[test]
    fn detached_restart_line_quotes_and_logs() {
        let cli =
            <Cli as clap::Parser>::try_parse_from(["bridle", "--project", "my proj", "status"])
                .unwrap();
        let l = detached_restart_line(
            Path::new("/bin/bridle"),
            &cli,
            "advisor/a",
            true,
            Path::new("/h/restart-a.log"),
        );
        assert_eq!(
            l,
            "'env' 'BRIDLE_RESTART_DETACHED=1' 'BRIDLE_RESTART_OWN=1' '/bin/bridle' '--project' \
             'my proj' 'session' 'restart' 'advisor/a' '--fresh' </dev/null >'/h/restart-a.log' 2>&1"
        );
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn handover_request_keeps_the_reason_and_uses_the_resolver() {
        let d = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(d.path().join(".bridle/handover")).expect("dir");
        std::fs::write(d.path().join(".bridle/handover/advisor.md"), "MY TEXT").expect("w");
        let why = "The human has configured your session to hand over at 3:00 AM every day.";
        let advisor = handover_request(d.path(), "advisor/notes", Some(why), false);
        assert!(
            advisor.starts_with(why) && advisor.contains("MY TEXT"),
            "{advisor}"
        );
        let aide = handover_request(d.path(), "aide", None, false);
        assert!(
            aide.starts_with("The human is restarting") && aide.contains("cannot be summarised")
        );
        for text in [&advisor, &aide] {
            assert!(
                text.contains("copy anything they are typing") && text.contains("10 minutes"),
                "{text}"
            );
        }
        let stop = handover_request(d.path(), "aide", None, true);
        assert!(!stop.contains("about to restart"), "{stop}");
    }

    #[test]
    fn relaunch_names_the_advisor_and_project() {
        assert_eq!(
            relaunch_command("advisor/alice", Some("meta")),
            "bridle --project meta session advisor alice"
        );
        assert_eq!(relaunch_command("advisor", None), "bridle session advisor");
    }

    #[test]
    fn names_follow_project_and_suffix() {
        assert_eq!(session_name("orch", None, "bridle", ""), "orch-bridle");
        assert_eq!(
            session_name("orch", None, "meta-notes", "nuc"),
            "orch-meta-notes-nuc"
        );
        assert_eq!(
            session_name("advisor", Some("alice"), "meta-notes", "nuc"),
            "advisor-alice-meta-notes-nuc"
        );
        assert_eq!(session_name("advisor", None, "p", ""), "advisor-p");
    }

    #[test]
    fn settings_are_valid_json() {
        for s in [orchestrator_settings(), advisor_settings()] {
            serde_json::from_str::<serde_json::Value>(&s).expect("json");
        }
    }

    #[test]
    fn session_settings_deny_the_question_dialog() {
        for s in [orchestrator_settings(), advisor_settings()] {
            let v: serde_json::Value = serde_json::from_str(&s).expect("json");
            let deny = v["permissions"]["deny"].as_array().expect("deny");
            assert!(deny.iter().any(|d| d == "AskUserQuestion"), "{s}");
        }
    }

    #[test]
    fn session_settings_turn_prompt_suggestions_off() {
        for s in [orchestrator_settings(), advisor_settings()] {
            let v: serde_json::Value = serde_json::from_str(&s).expect("json");
            assert_eq!(v["promptSuggestionEnabled"], false);
        }
    }

    #[test]
    fn only_the_orchestrator_may_restart_the_daemon_and_stop_agents() {
        let o: serde_json::Value = serde_json::from_str(&orchestrator_settings()).expect("json");
        assert_eq!(
            o["permissions"]["allow"],
            serde_json::json!(["Bash(bridle daemon restart:*)", "Bash(bridle agent stop:*)"])
        );
        assert!(o["permissions"]["deny"].is_array());
        let a: serde_json::Value = serde_json::from_str(&advisor_settings()).expect("json");
        assert!(a["permissions"]["allow"].is_null());
    }

    #[test]
    fn auto_mode_environment_is_in_the_settings() {
        let dir = tempfile::tempdir().expect("tmp");
        let v: serde_json::Value =
            serde_json::from_str(&with_auto_mode(&advisor_settings(), dir.path(), dir.path()))
                .expect("json");
        let env = v["autoMode"]["environment"].as_array().expect("array");
        assert_eq!(env[0], "$defaults");
        assert!(env[1].as_str().expect("str").contains("wt"));
        assert!(v["hooks"]["Stop"].is_array());
    }

    #[test]
    fn layer_hooks_merge_after_bridles_own() {
        let mut layer = std::collections::BTreeMap::new();
        layer.insert(
            "UserPromptSubmit".to_string(),
            serde_json::json!([{"hooks":[{"type":"command","command":"date"}]}]),
        );
        layer.insert(
            "PreToolUse".to_string(),
            serde_json::json!([{"hooks":[{"type":"command","command":"guard"}]}]),
        );
        let v: serde_json::Value =
            serde_json::from_str(&with_layer_hooks(&advisor_settings(), &layer)).expect("json");
        let ups = v["hooks"]["UserPromptSubmit"].as_array().expect("array");
        assert_eq!(ups.len(), 2);
        assert_eq!(ups[0]["hooks"][0]["command"], "bridle focus gate");
        assert_eq!(ups[1]["hooks"][0]["command"], "date");
        assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "guard");
        assert!(v["hooks"]["Stop"].is_array() && v["hooks"]["SessionStart"].is_array());
        assert!(v["permissions"]["deny"].is_array());
    }

    #[test]
    fn session_settings_have_the_reply_hook() {
        for s in [orchestrator_settings(), advisor_settings()] {
            assert!(s.contains("bridle focus reply"));
            assert!(s.contains("bridle hook link-check"));
            assert!(s.contains("bridle hook waiter-check"));
            serde_json::from_str::<serde_json::Value>(&s).expect("json");
        }
    }

    #[test]
    fn lean_settings_deny_edit_focus_files_not_write() {
        for s in [orchestrator_settings(), advisor_settings()] {
            assert!(
                s.contains("\"Edit(~/.bridle/focus*)\""),
                "Edit(~/.bridle/focus*) should be denied"
            );
            assert!(
                s.contains("\"Edit(~/.bridle/config.toml)\""),
                "Edit(~/.bridle/config.toml) should be denied"
            );
            assert!(
                !s.contains("\"Write(~/.bridle/focus*)\""),
                "Write(~/.bridle/focus*) should not be denied"
            );
            assert!(
                !s.contains("\"Write(~/.bridle/config.toml)\""),
                "Write(~/.bridle/config.toml) should not be denied"
            );
        }
    }

    #[test]
    fn signals_are_named() {
        assert_eq!(how_ended(0), "exit 0");
        assert_eq!(how_ended(143), "exit 143 (SIGTERM)");
    }

    #[test]
    fn advisor_prompt_with_name_includes_name_and_inbox_instruction() {
        let prompt = advisor_prompt(Some("alice"));
        assert!(
            prompt.contains("You are advisor alice"),
            "prompt should contain advisor name"
        );
        assert!(
            prompt.contains("bridle inbox --json"),
            "prompt should instruct reading inbox"
        );
        assert!(
            prompt.contains("For advisor alice:"),
            "prompt should filter for messages to this advisor"
        );
    }

    #[test]
    fn advisor_prompt_without_name_is_unchanged() {
        let prompt = advisor_prompt(None);
        let expected = "Run `bridle orchestrator prime advisor` and follow what it prints. Say hello to the human in one line, then wait.";
        assert_eq!(prompt, expected);
    }
}
