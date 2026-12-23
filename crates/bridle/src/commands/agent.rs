//! Agent commands: spawn, agents, show, interrupt, stop, resume, renew, rm, logs.

use super::*;

/// The wait a `bridle agent wake` or `bridle orchestrator wait-for-wake` asks for when it has no
/// `--timeout`: the cap, which the CLI sends so it agrees with what it prints (the daemon's bare
/// orchestrator route defaults to 25 min for raw API callers).
pub(super) const WAKE_WAIT_SECS: u64 = 6900;

/// The wait to request: `--timeout` or the cap, never over the cap.
pub(super) fn wake_wait_secs(requested: Option<u64>) -> u64 {
    requested.unwrap_or(WAKE_WAIT_SECS).min(WAKE_WAIT_SECS)
}

pub(super) async fn spawn(cli: &Cli, args: &SpawnArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let prompt = match (&args.prompt, &args.prompt_file) {
        (Some(p), _) => Some(p.clone()),
        (None, Some(f)) => {
            let content = if f.to_string_lossy() == "-" {
                std::io::read_to_string(std::io::stdin()).context("reading from stdin")?
            } else {
                std::fs::read_to_string(f).with_context(|| format!("reading {}", f.display()))?
            };
            Some(content)
        }
        (None, None) => None,
    };
    let workdir = if args.worktree {
        Some(Workdir::Worktree {
            base: args.base.clone(),
        })
    } else if args.in_repo {
        Some(Workdir::Repo)
    } else {
        args.cwd.as_ref().map(|p| Workdir::Path {
            path: p.to_string_lossy().into_owned(),
        })
    };
    let req = SpawnRequest {
        role: args.role.clone(),
        name: args.name.clone(),
        prompt,
        workdir,
        model: args.model.clone(),
        extra_allowed_tools: args.allow_tool.clone(),
        extra_env: args.env.clone(),
        ignore_budget: args.ignore_budget,
        components: args.component.clone(),
        ticket: args.ticket.clone(),
    };
    let agent = client.spawn(&req).await?;
    print_agent(cli, &agent)
}

/// No turn has ended yet, not a real zero-sized context.
pub(super) fn format_context_tokens(tokens: Option<u64>) -> String {
    match tokens {
        Some(n) => format_tokens(n),
        None => "-".to_string(),
    }
}

pub(super) fn print_agent(cli: &Cli, agent: &bridle_api::Agent) -> Result<(), CliError> {
    if cli.json {
        render::print_json(agent)?;
    } else {
        println!(
            "{} ({}) role={} state={}",
            agent.name, agent.id, agent.role, agent.state
        );
    }
    Ok(())
}

pub(super) async fn agents(cli: &Cli, args: &AgentsArgs) -> Result<(), CliError> {
    if args.all_projects {
        return agents_all_projects(cli, args.all).await;
    }
    let client = client_for_read(cli).await?;
    let mut list = client.list_agents().await?;
    if !args.all {
        list.retain(|a| a.state.is_running());
    }
    // Interactive sessions are not agents; the table lists them below (JSON stays agents only).
    let sessions = if cli.json {
        Vec::new()
    } else {
        client.status().await?.sessions
    };
    if cli.json {
        render::print_json(&list)?;
    } else if list.is_empty() && sessions.is_empty() {
        println!("no agents");
    } else {
        println!(
            "{:<12} {:<14} {:<10} {:<9} {:<10} {:>5} {:>9} {:>9}",
            "ID", "NAME", "ROLE", "STATE", "MODEL", "TURNS", "COST", "CONTEXT"
        );
        for a in &list {
            println!(
                "{:<12} {:<14} {:<10} {:<9} {:<10} {:>5} {:>9} {:>9}",
                a.id,
                a.name,
                a.role,
                a.state.to_string(),
                a.model,
                a.turns,
                format_cost_dollars(a.cost_usd_total),
                format_context_tokens(a.context_tokens),
            );
        }
        for s in &sessions {
            println!(
                "{:<12} {:<14} {:<10} {:<9} {:<10} {:>5} {:>9} {:>9}",
                "-",
                s.identity,
                "session",
                "-",
                "-",
                "-",
                "-",
                format_context_tokens(s.tokens),
            );
        }
    }
    Ok(())
}

/// The verdict on each agent and session, or the evidence for one (br-abnq). The daemon does
/// the diagnosing; this only prints it.
pub(super) async fn agent_status(cli: &Cli, args: &AgentStatusArgs) -> Result<(), CliError> {
    let unreachable = |e: CliError| {
        if !cli.json && matches!(e, CliError::Unreachable(_)) {
            println!("unknown: daemon unreachable");
        }
        e
    };
    let client = client_for_read(cli).await.map_err(unreachable)?;
    let query = bridle_api::types::AgentStatusQuery {
        name: args.name.clone(),
    };
    let list = client
        .agent_status(&query)
        .await
        .map_err(|e| unreachable(e.into()))?;
    if cli.json {
        render::print_json(&list)?;
    } else if args.name.is_some() {
        for r in &list.reports {
            print_status_report(r);
        }
    } else if list.reports.is_empty() {
        println!("no agents or sessions");
    } else {
        println!(
            "{:<20} {:<12} {:>8} {:>6}  VERDICT",
            "NAME", "KIND", "CONTEXT", "UNREAD"
        );
        for r in &list.reports {
            println!(
                "{:<20} {:<12} {:>8} {:>6}  {}",
                r.name,
                r.kind,
                format_context_tokens(r.context_tokens),
                r.unread,
                verdict_line(r)
            );
        }
    }
    Ok(())
}

fn verdict_line(r: &bridle_api::types::AgentStatusReport) -> String {
    use bridle_api::types::Verdict;
    let verdict = match r.verdict {
        Verdict::Working => "working",
        Verdict::Listening => "listening",
        Verdict::Stuck => "stuck",
        Verdict::NotRunning => "not running",
        Verdict::Unknown => "unknown",
    };
    match &r.why {
        Some(why) => format!("{verdict}: {why}"),
        None => verdict.to_string(),
    }
}

fn print_status_report(r: &bridle_api::types::AgentStatusReport) {
    let now = chrono::Utc::now();
    let ago = |t: chrono::DateTime<chrono::Utc>| format!("{}m", (now - t).num_minutes().max(0));
    let row = |label: &str, value: String| println!("  {label:<9} {value}");
    println!("{}", verdict_line(r));
    row("name", format!("{} ({})", r.name, r.kind));
    if let Some(pid) = r.pid {
        let pane = r.pane.as_ref().map(|p| format!(", pane {p}"));
        let up = r.started_at.map(|t| format!(", up {}", ago(t)));
        row(
            "process",
            format!(
                "pid {pid}{}{}",
                pane.unwrap_or_default(),
                up.unwrap_or_default()
            ),
        );
    }
    let step = r.context_step.as_ref().map(|s| format!(" ({s})"));
    row(
        "context",
        format!(
            "{}{}",
            format_context_tokens(r.context_tokens),
            step.unwrap_or_default()
        ),
    );
    if let Some(h) = &r.handover {
        row("handover", h.clone());
    }
    let since = r
        .claude_status_since
        .map(|t| format!(" for {}", ago(t)))
        .unwrap_or_default();
    row(
        "turn",
        r.claude_status
            .as_ref()
            .map_or_else(|| "unknown".to_string(), |s| format!("{s}{since}")),
    );
    if let Some(l) = &r.listener {
        row("listener", l.clone());
    }
    let oldest = r
        .oldest_unread_at
        .map(|t| format!(", oldest {}", ago(t)))
        .unwrap_or_default();
    row("unread", format!("{}{oldest}", r.unread));
    row(
        "activity",
        r.last_activity
            .map_or_else(|| "unknown".to_string(), |t| format!("{} ago", ago(t))),
    );
    for note in &r.notes {
        row("note", note.clone());
    }
}

async fn agents_all_projects(cli: &Cli, include_stopped: bool) -> Result<(), CliError> {
    let answers = fanout::fan_out(discovery::list_registry(), move |c: Client| async move {
        let mut list = c.list_agents().await.map_err(|e| e.to_string())?;
        if !include_stopped {
            list.retain(|a| a.state.is_running());
        }
        Ok(list)
    })
    .await;
    if cli.json {
        render::print_json(&answers)?;
        return Ok(());
    }
    fanout::print_unreachable(&answers);
    if answers.iter().all(|a| a.items.is_empty()) {
        println!("no agents");
        return Ok(());
    }
    println!(
        "{:<16} {:<12} {:<14} {:<10} {:<9} {:<10} {:>5} {:>9} {:>9}",
        "PROJECT", "ID", "NAME", "ROLE", "STATE", "MODEL", "TURNS", "COST", "CONTEXT"
    );
    for ans in &answers {
        for a in &ans.items {
            println!(
                "{:<16} {:<12} {:<14} {:<10} {:<9} {:<10} {:>5} {:>9} {:>9}",
                ans.project,
                a.id,
                a.name,
                a.role,
                a.state.to_string(),
                a.model,
                a.turns,
                format_cost_dollars(a.cost_usd_total),
                format_context_tokens(a.context_tokens),
            );
        }
    }
    Ok(())
}

/// `bridle session list [--all-projects]`: the same fields as the `session` lines of `bridle status`.
pub(crate) async fn list_sessions(cli: &Cli, all_projects: bool) -> Result<(), CliError> {
    let answers = if all_projects {
        fanout::fan_out(discovery::list_registry(), async |c: Client| {
            Ok(c.status().await.map_err(|e| e.to_string())?.sessions)
        })
        .await
    } else {
        let client = client_for_read(cli).await?;
        let status = client.status().await?;
        vec![fanout::ProjectAnswer {
            project: status.daemon.project,
            items: status.sessions,
            error: None,
        }]
    };
    if cli.json {
        if all_projects {
            render::print_json(&answers)?;
        } else {
            render::print_json(&answers[0].items)?;
        }
        return Ok(());
    }
    if all_projects {
        fanout::print_unreachable(&answers);
    }
    if answers.iter().all(|a| a.items.is_empty()) {
        println!("no sessions");
        return Ok(());
    }
    let now = chrono::Utc::now();
    let mins = |t: chrono::DateTime<chrono::Utc>| (now - t).num_minutes().max(0);
    println!(
        "{:<16} {:<28} {:<14} {:>9} {:>7} ACTIVE",
        "PROJECT", "SESSION", "MACHINE", "CONTEXT", "UP"
    );
    for ans in &answers {
        for s in &ans.items {
            println!(
                "{:<16} {:<28} {:<14} {:>9} {:>6}m {}",
                s.project.as_deref().unwrap_or(&ans.project),
                s.identity,
                s.machine.as_deref().unwrap_or("?"),
                format_context_tokens(s.tokens),
                mins(s.started_at),
                s.last_activity
                    .map_or("never".into(), |t| format!("{}m ago", mins(t)))
            );
        }
    }
    Ok(())
}

pub(super) async fn show(cli: &Cli, args: &ShowArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let agent = client.get_agent(&args.agent).await?;
    if cli.json {
        render::print_json(&agent)?;
    } else {
        println!("id          {}", agent.id);
        println!("name        {}", agent.name);
        println!("role        {}", agent.role);
        println!("state       {}", agent.state);
        println!("model       {}", agent.model);
        println!("cwd         {}", agent.cwd);
        if let Some(w) = &agent.worktree {
            println!("worktree    {w}");
        }
        if let Some(b) = &agent.branch {
            println!("branch      {b}");
        }
        println!("turns       {}", agent.turns);
        println!("cost        ${}", format_cost_dollars(agent.cost_usd_total));
        println!("held msgs   {}", agent.held_messages);
        println!("unacked     {}", agent.unacked_messages);
        println!(
            "context     {}",
            format_context_tokens(agent.context_tokens)
        );
        if let Some(exit) = &agent.exit {
            println!(
                "exit        code={:?} signal={:?} reason={}",
                exit.code, exit.signal, exit.reason
            );
        }
    }
    Ok(())
}

pub(super) async fn interrupt(cli: &Cli, args: &InterruptArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let resp = client
        .interrupt(
            &args.agent,
            &InterruptRequest {
                drop_held: args.drop_held,
            },
        )
        .await?;
    if cli.json {
        render::print_json(&resp)?;
    } else {
        println!(
            "interrupted {} (dropped {} held)",
            args.agent, resp.dropped_held
        );
    }
    Ok(())
}

pub(super) async fn stop(cli: &Cli, args: &StopArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let agent = client
        .stop(&args.agent, &StopRequest { now: args.now })
        .await?;
    print_agent(cli, &agent)
}

pub(super) async fn resume(cli: &Cli, args: &crate::cli::ResumeArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let agent = client
        .resume(
            &args.agent,
            &ResumeRequest {
                ignore_budget: args.ignore_budget,
            },
        )
        .await?;
    print_agent(cli, &agent)
}

pub(super) async fn renew(cli: &Cli, args: &crate::cli::RenewArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let agent = client
        .renew(
            &args.agent,
            &RenewRequest {
                ignore_budget: args.ignore_budget,
            },
        )
        .await?;
    print_agent(cli, &agent)
}

pub(super) async fn rm(cli: &Cli, args: &RmArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    client
        .remove(
            &args.agent,
            &RemoveQuery {
                force: args.force,
                delete_branch: args.delete_branch,
            },
        )
        .await?;
    if cli.json {
        render::print_json(&serde_json::json!({"removed": args.agent}))?;
    } else {
        println!("removed {}", args.agent);
    }
    Ok(())
}

/// Whether stdout is `/dev/null`, compared by device and inode through `/dev/fd/1` (no unsafe).
/// A shell `&` is not checked: with no tty (a Claude Code command has none either) a background
/// job can't be told from a foreground one.
fn stdout_is_dev_null() -> bool {
    use std::os::unix::fs::MetadataExt;
    match (
        std::fs::metadata("/dev/fd/1"),
        std::fs::metadata("/dev/null"),
    ) {
        (Ok(out), Ok(null)) => out.dev() == null.dev() && out.ino() == null.ino(),
        _ => false,
    }
}

/// `bridle agent wake <identifier>`: the daemon holds the request until it decides the
/// principal should wake. Exit 0 woken, 4 timed out, 5 superseded by a newer wait from this
/// session or stopped with `--stop`, 6 the daemon is restarting or stopping.
pub(super) async fn wake(cli: &Cli, args: &WakeArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    // The launcher's pid (`bridle session`); a bare shell has none and replaces nothing.
    let session = std::env::var("BRIDLE_SESSION_PID")
        .ok()
        .filter(|s| !s.is_empty());
    if args.stop {
        let stopped = client
            .stop_wake(&bridle_api::types::StopWakeRequest {
                principal: args.identifier.clone(),
                session: session.clone().filter(|_| args.identifier.is_none()),
            })
            .await?
            .stopped;
        if cli.json {
            render::print_json(&serde_json::json!({"stopped": stopped}))?;
        } else if stopped == 0 {
            println!("no wait open");
        } else {
            println!("stopped {stopped} wait(s)");
        }
        return Ok(());
    }
    if stdout_is_dev_null() {
        return Err(CliError::Other(anyhow::anyhow!(
            "refusing to wait with stdout discarded (> /dev/null): a message handed to a waiter \
             whose output is lost is never seen. Run it in the foreground, or as a Claude Code \
             background command, and read its output"
        )));
    }
    let identifier = args.identifier.clone().unwrap_or_default();
    let timeout_secs = wake_wait_secs(args.timeout);
    // On stderr so `--json` output stays clean.
    eprintln!(
        "waiting as {identifier} (pid {}, timeout {timeout_secs} s)",
        std::process::id()
    );
    let got = client
        .principal_wake(&bridle_api::types::PrincipalWakeQuery {
            principal: identifier.clone(),
            timeout_secs: Some(timeout_secs),
            session,
            pid: Some(std::process::id()),
        })
        .await?;
    if got
        .reasons
        .iter()
        .any(|r| r.reason == bridle_api::types::WAIT_SUPERSEDED_WAKE)
    {
        if cli.json {
            render::print_json(&got)?;
        }
        return Err(CliError::Superseded(
            "superseded by a newer wait (or stopped); nothing was marked read".to_string(),
        ));
    }
    let stopping = got
        .reasons
        .iter()
        .find(|r| r.reason == bridle_api::types::DAEMON_STOPPING_WAKE);
    if let Some(r) = stopping {
        if cli.json {
            render::print_json(&got)?;
        }
        return Err(CliError::Stopping(format!(
            "daemon {}; re-arm once it is back",
            r.text.as_deref().unwrap_or("restarting or shutting down")
        )));
    }
    // Background turns never run the UserPromptSubmit hook, so the focus gate rides on the wake
    // (br-9s8u). On stderr with --json so the JSON stays clean.
    if let Some(text) = crate::focus::wake_text_now() {
        if cli.json {
            eprintln!("{text}");
        } else {
            println!("{text}");
        }
    }
    if got.reasons.is_empty() {
        if cli.json {
            println!("{{\"reasons\":[]}}");
        }
        return Err(CliError::Timeout(format!(
            "nothing woke {identifier} before the timeout"
        )));
    }
    if cli.json {
        render::print_json(&got)?;
    } else {
        for r in &got.reasons {
            match (&r.task, &r.event) {
                (Some(task), Some(event)) => println!("{}: {task} {event}", r.reason),
                _ if !r.messages.is_empty() => {
                    for m in &r.messages {
                        let from = m.from_address.as_deref().unwrap_or(&m.from);
                        println!("message {} from {from}:\n{}", m.id, m.body);
                        if let Some(line) = bridle_api::address::reply_line(m) {
                            println!("{line}");
                        }
                    }
                }
                // The orchestrator's reasons: the text, then the raw fact, as wait-for-wake does.
                _ if r.detail.is_some() => {
                    println!("{}: {}", r.reason, r.text.as_deref().unwrap_or_default());
                    println!("{}", r.detail.as_ref().unwrap_or(&serde_json::Value::Null));
                }
                _ => println!("{}: {}", r.reason, r.message_ids.join(" ")),
            }
        }
    }
    Ok(())
}

pub(super) async fn logs(cli: &Cli, args: &LogsArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let mut since = args.since;
    loop {
        let lines = client.transcript(&args.agent, since, None).await?;
        for line in &lines {
            since = Some(line.n);
            print_transcript_line(line, args.raw);
        }
        if !args.follow {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

pub(super) fn print_transcript_line(line: &bridle_api::TranscriptLine, raw: bool) {
    if raw {
        println!("{}", line.line);
        return;
    }
    if line.dir != "out" {
        return;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&line.line) else {
        return;
    };
    for rendered in render::render_stream_json_line(&value) {
        println!("{rendered}");
    }
}

#[cfg(test)]
mod tests {
    use super::wake_wait_secs;

    #[test]
    fn a_wake_with_no_timeout_waits_the_cap() {
        assert_eq!(wake_wait_secs(None), 6900);
        assert_eq!(wake_wait_secs(Some(60)), 60);
        assert_eq!(wake_wait_secs(Some(9000)), 6900);
    }
}
