//! Commands called by Claude Code hooks: statusline, stop-check, arch-guard.

use super::*;

/// Claude Code's statusLine command (docs/design/cli.md, docs/design/usage-and-budget.md
/// "Where bridle can see usage"). Reads Claude Code's JSON from stdin and prints a short
/// line back. Its daemon calls (the counts, and the post of the session's running cost and
/// tokens that `bridle usage` counts as external usage, hd28) are best effort with a short
/// timeout, so they can't fail or stall the line. It also writes the session's context size
/// to a local file (`statusline::record_context`, ticket c9zm).
pub(super) async fn statusline(_cli: &Cli) -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    let report = crate::statusline::parse(&input);
    crate::statusline::record_context(&report);
    let workspace_dir = crate::statusline::workspace_dir(&input);
    let folder = workspace_dir
        .as_deref()
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let branch = workspace_dir
        .as_deref()
        .and_then(crate::statusline::git_branch);
    let mut line = crate::statusline::render_line(&report, folder.as_deref(), branch.as_deref());
    let cwd = workspace_dir
        .clone()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    let token_path = discovery::statusline_token_path();
    let mut post = report.clone();
    post.identity = Some(crate::statusline::session_identity(
        std::env::var("BRIDLE_AS").ok().as_deref(),
        std::env::var("BRIDLE_ADVISOR_NAME").ok().as_deref(),
    ));
    let (counts, counted) = tokio::join!(
        bridle_counts(&cwd, &ProcessEnv, &token_path),
        post_statusline_report(&cwd, &ProcessEnv, &token_path, &post)
    );
    if let Some(counts) = counts {
        line.push_str(" \u{b7} ");
        line.push_str(&counts);
    }
    if !counted {
        line.push_str(" | usage not counted");
    }
    println!("{line}");
    Ok(())
}

/// Claude Code's Stop hook for the worker role (docs/design/coordination.md,
/// docs/spikes/05-stop-hook-findings.md). Per the protocol there: allow
/// immediately (print nothing) when `stop_hook_active` is set, on any error
/// of bridle's own reaching the daemon, and whenever every claimed task has
/// a thread entry since it was claimed; block (print the flat
/// `decision`/`reason` JSON) only for the first claim missing one, or for a
/// finished-looking tree (clean, commits ahead) whose task lacks a summary or
/// a `done:` report.
pub(super) async fn stop_check(cli: &Cli) -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if input
        .get("stop_hook_active")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return Ok(());
    }
    let Ok(client) = client_for_read(cli).await else {
        return Ok(());
    };
    let Ok(claimed) = client.list_tasks_claimed_by("me").await else {
        return Ok(());
    };
    if let Some(task) = crate::stop_check::first_unacknowledged_claim(&claimed) {
        println!(
            "{}",
            crate::stop_check::block_json(&crate::stop_check::reason_for(task))
        );
        return Ok(());
    }
    let finished = std::env::current_dir()
        .map(|d| crate::stop_check::looks_finished(&d))
        .unwrap_or(false);
    if finished && !claimed.is_empty() {
        // Blocking work: keep it off the runtime. Config errors allow.
        let reason = tokio::task::spawn_blocking(|| {
            let dir = std::env::current_dir().ok()?;
            let config = bridle_daemon::config::Config::load(&dir).ok()?;
            crate::stop_check::unchecked_head_reason(&dir, Some(config.commands.worker_check()))
        })
        .await
        .ok()
        .flatten();
        if let Some(reason) = reason {
            println!("{}", crate::stop_check::block_json(&reason));
            return Ok(());
        }
    }
    if let Some(task) = crate::stop_check::first_unreported_finish(&claimed, finished) {
        println!(
            "{}",
            crate::stop_check::block_json(&crate::stop_check::unreported_reason_for(task))
        );
    }
    Ok(())
}

/// Claude Code's PreToolUse hook guarding `design/architecture/`
/// (docs/design/architecture-tier.md). Allows (prints nothing) unless the
/// call edits a file there, the caller is a worker agent, and none of its
/// claimed tasks is an `arch-revision`; any error of bridle's own allows.
pub(super) async fn arch_guard(cli: &Cli) -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    let Some(path) = crate::arch_guard::edited_path(&input) else {
        return Ok(());
    };
    let cwd = input.get("cwd").and_then(serde_json::Value::as_str);
    if !crate::arch_guard::is_architecture_path(&path, cwd) {
        return Ok(());
    }
    let Ok(client) = client_for_read(cli).await else {
        return Ok(());
    };
    let Ok(status) = client.status().await else {
        return Ok(());
    };
    // Humans and other non-agent principals are never guarded.
    let Some(name) = status.principal.strip_prefix("agent:") else {
        return Ok(());
    };
    let Ok(agent) = client.get_agent(name).await else {
        return Ok(());
    };
    if agent.role != "worker" {
        return Ok(());
    }
    let Ok(claimed) = client.list_tasks_claimed_by("me").await else {
        return Ok(());
    };
    if crate::arch_guard::should_deny(&path, cwd, &claimed) {
        println!(
            "{}",
            crate::arch_guard::deny_json(&crate::arch_guard::deny_reason(&path))
        );
    }
    Ok(())
}

/// Claude Code's PreToolUse hook for Bash: refuses killing by name that the
/// `pkill`/`killall` deny rules can't match (rule `no-kill-by-name`). Pure
/// stdin to stdout; anything unparseable allows.
pub(super) fn kill_guard() -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if let Some(reason) = crate::kill_guard::refusal(&input) {
        println!("{}", crate::arch_guard::deny_json(&reason));
    }
    Ok(())
}

/// Claude Code's PreToolUse hook for Bash: refuses whole-disk and home-folder searches
/// (rule `no-whole-disk-search`). Pure stdin to stdout; anything unparseable allows.
pub(super) fn search_guard() -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if let Some(reason) = crate::search_guard::refusal(&input) {
        println!("{}", crate::arch_guard::deny_json(&reason));
    }
    Ok(())
}

/// Claude Code's PreToolUse hook for Write/Edit/NotebookEdit: refuses a path that collides
/// case-insensitively with an existing sibling (rule `no-case-colliding-paths`).
pub(super) fn case_guard() -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if let Some(reason) = crate::case_guard::refusal(&input) {
        println!("{}", crate::arch_guard::deny_json(&reason));
    }
    Ok(())
}

/// `bridle case-check`: scans `git ls-files` for case-insensitive collisions (rule
/// `no-case-colliding-paths`); exit 1 naming each pair.
pub(super) fn case_check() -> Result<(), CliError> {
    let out = std::process::Command::new("git")
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| CliError::Other(anyhow::anyhow!("git ls-files: {e}")))?;
    if !out.status.success() {
        return Err(CliError::Other(anyhow::anyhow!(
            "git ls-files failed (not a git checkout?)"
        )));
    }
    let paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect();
    let hits = crate::case_guard::tracked_collisions(&paths);
    if hits.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = hits.iter().map(|(a, b)| format!("  {a} <-> {b}")).collect();
    Err(CliError::Other(anyhow::anyhow!(
        "case-colliding tracked paths (break macOS and Windows checkouts; rule no-case-colliding-paths):\n{}",
        list.join("\n")
    )))
}

/// Claude Code's Stop hook for the orchestrator, advisor and aide sessions (ticket 9dcz): blocks
/// once when the reply names task or ticket IDs without a link (rule `link-ids-for-the-human`).
/// Allows (prints nothing) on the second pass, with no `public_url`, with nothing to flag, and on
/// any error or after 5 s.
pub(super) async fn link_check(cli: &Cli) -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if input["stop_hook_active"].as_bool().unwrap_or(false) {
        return Ok(());
    }
    let Some(text) = input["last_assistant_message"].as_str() else {
        return Ok(());
    };
    let work = async {
        let repo = crate::ticket::repo_root().ok()?;
        let base =
            bridle_daemon::config::ui_base_url(&bridle_api::discovery::bridle_home(), Some(&repo))
                .ok()??;
        let prefix = crate::ticket::own_prefix(cli, &repo).await.ok()?;
        let project = crate::project::resolve(cli).ok()?;
        let own = crate::link_check::Owner {
            ids: crate::link_check::ticket_ids(&repo),
            project,
            prefix,
        };
        // Other projects on this machine, from the registry: a reply may name their tickets.
        let others: Vec<_> = bridle_api::discovery::list_registry()
            .into_iter()
            .filter(|d| d.project != own.project)
            .filter_map(|d| {
                Some(crate::link_check::Owner {
                    ids: crate::link_check::ticket_ids(std::path::Path::new(&d.repo)),
                    prefix: d.task_prefix?,
                    project: d.project,
                })
            })
            .collect();
        let prefixes: Vec<&str> = std::iter::once(own.prefix.as_str())
            .chain(others.iter().map(|o| o.prefix.as_str()))
            .collect();
        let exists = |id: &str| own.ids.contains(id) || others.iter().any(|o| o.ids.contains(id));
        let ids = crate::link_check::unlinked_ids(text, &prefixes, exists);
        if ids.is_empty() {
            return None;
        }
        let mut links = Vec::new();
        for id in ids {
            let (project, target) = crate::link_check::owning(&id, &own, &others)?;
            let url =
                crate::link::url(&base, &target, || Ok(project.to_string()), |_| None).ok()?;
            links.push((id, url));
        }
        Some(crate::link_check::reason(&links))
    };
    if let Ok(Some(reason)) = tokio::time::timeout(std::time::Duration::from_secs(5), work).await {
        println!("{}", crate::stop_check::block_json(&reason));
    }
    Ok(())
}

/// The wake identity of the interactive session `role` (`BRIDLE_AS`) and the launcher session
/// its waits carry. The orchestrator's launcher sets no session, so any wait of its counts.
fn waiter_identity(
    role: &str,
    advisor: Option<&str>,
    session: Option<String>,
) -> Option<(String, Option<String>)> {
    match role {
        "orchestrator" => Some(("external:orchestrator".to_string(), None)),
        "aide" => Some(("external:aide".to_string(), session)),
        "advisor" => Some((
            match advisor {
                Some(n) => format!("external:advisor/{n}"),
                None => "external:advisor".to_string(),
            },
            session,
        )),
        _ => None,
    }
}

fn waiter_reason(identity: &str) -> String {
    format!(
        "No wake is open for this session, so messages to {identity} will sit unread. Before \
         ending your turn run `bridle agent wake {identity} --timeout 5400` as one background \
         command. To stop waiting on purpose: `bridle agent wake --stop {identity}`."
    )
}

/// Claude Code's Stop hook for the orchestrator, advisor and aide sessions (br-sz22): blocks once
/// when the turn ends with no `bridle agent wake` open. Allows (prints nothing) on the second
/// pass, after `--stop`, outside such a session, on any error (an older daemon included) and
/// after 5 s.
pub(super) async fn waiter_check(cli: &Cli) -> Result<(), CliError> {
    let input: serde_json::Value = std::io::read_to_string(std::io::stdin())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    if input["stop_hook_active"].as_bool().unwrap_or(false) {
        return Ok(());
    }
    let var = |n: &str| std::env::var(n).ok().filter(|s| !s.is_empty());
    if var("BRIDLE_AGENT_ID").is_some() {
        return Ok(());
    }
    let Some((identity, session)) = var("BRIDLE_AS").and_then(|role| {
        waiter_identity(
            &role,
            var("BRIDLE_ADVISOR_NAME").as_deref(),
            var("BRIDLE_SESSION_PID"),
        )
    }) else {
        return Ok(());
    };
    let work = async {
        let query = bridle_api::types::WakeStatusQuery {
            principal: identity.clone(),
            session,
        };
        client_for(cli).await.ok()?.wake_status(&query).await.ok()
    };
    if let Ok(Some(status)) = tokio::time::timeout(std::time::Duration::from_secs(5), work).await
        && !status.waiting
        && !status.stopped
    {
        println!(
            "{}",
            crate::stop_check::block_json(&waiter_reason(&identity))
        );
    }
    Ok(())
}
