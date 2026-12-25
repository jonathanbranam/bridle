//! Top-level commands: status, send, inbox, events, wait, tui, token, port, probe.

use super::*;

/// Exits 1 unless the latest result is a success, so a manager can gate a
/// merge on it without `gh`.
pub(super) async fn ci(cli: &Cli) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let status = client.status().await?;
    if cli.json {
        render::print_json(&status.ci)?;
    }
    match status.ci {
        Some(ci) => {
            if !cli.json {
                let age = (chrono::Utc::now() - ci.completed_at).num_minutes().max(0);
                println!(
                    "{} {} {}m ago {}",
                    ci.sha,
                    ci.conclusion,
                    age,
                    ci.url.as_deref().unwrap_or("")
                );
                if let Some(failures) = &ci.failures {
                    println!("{failures}");
                }
            }
            if ci.conclusion == "success" {
                Ok(())
            } else {
                Err(CliError::Other(anyhow::anyhow!("CI is {}", ci.conclusion)))
            }
        }
        None => Err(CliError::Other(anyhow::anyhow!(no_ci_text(
            status.ci_github
        )))),
    }
}

fn no_ci_text(github: Option<bool>) -> &'static str {
    match github {
        Some(true) => {
            "no CI result yet: the daemon has seen no finished run on the integration branch \
             (if that's wrong, look for `CI watch` in its log)"
        }
        Some(false) => "no CI result: [ci] github is off",
        None => "no CI result yet",
    }
}

pub(super) async fn status(cli: &Cli) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let status = client.status().await?;
    if cli.json {
        render::print_json(&status)?;
    } else {
        println!("project    {}", status.daemon.project);
        println!("workspace  {}", status.daemon.workspace);
        println!("url        {}", status.daemon.url);
        println!("principal  {}", status.principal);
        println!(
            "claude     {}",
            status.claude_version.as_deref().unwrap_or("-")
        );
        println!("unread     {}", status.unread_human_messages);
        if let Some(ui) = &status.ui {
            println!("ui         {}", bridle_api::ui_version::describe(ui));
        }
        println!("home       {}", crate::home_project::status_line());
        if let Some(line) = crate::focus::status_line(&discovery::bridle_home(), chrono::Utc::now())
        {
            println!("focus      {line}");
        }
        if let Some(ci) = &status.ci {
            let age = (chrono::Utc::now() - ci.completed_at).num_minutes().max(0);
            println!(
                "ci         {} {} {}m ago {}",
                &ci.sha[..ci.sha.len().min(8)],
                ci.conclusion,
                age,
                ci.url.as_deref().unwrap_or("")
            );
        }
        if let Some(sp) = &status.state_push {
            match (&sp.failing, sp.last_pushed_at) {
                (Some(why), _) if sp.diverged => println!("state      push stopped: {why}"),
                (Some(why), _) => println!("state      state push failing: {why}"),
                (None, Some(at)) => println!(
                    "state      pushed {}m ago",
                    (chrono::Utc::now() - at).num_minutes().max(0)
                ),
                (None, None) => println!("state      nothing pushed yet"),
            }
        }
        if let Some(l) = &status.load {
            println!(
                "load       {:.1} on {} cores ({:.2} per core, hold above {:.1}){}",
                l.load1,
                l.cores,
                l.per_core,
                l.threshold,
                if l.holding { " HOLDING spawns" } else { "" }
            );
        }
        if status.draining {
            println!(
                "{}",
                drain_line(status.upgrade_waiting.as_deref(), &status.draining_on)
            );
        }
        if let Some(until) = status.postponed_until {
            println!(
                "upgrade    postponed until {}",
                until.with_timezone(&chrono::Local).format("%H:%M")
            );
        }
        for inc in &status.incidents {
            println!(
                "incident   {} {} ({}m)",
                inc.id,
                inc.title,
                (chrono::Utc::now() - inc.since).num_minutes().max(0)
            );
        }
        if !status.pending_tasks.is_empty() {
            println!(
                "pending    {} task(s) awaiting `bridle task ready`: {}",
                status.pending_tasks.len(),
                status
                    .pending_tasks
                    .iter()
                    .map(|t| t.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        for peer in &status.outbox {
            println!("{}", outbox_line(peer, chrono::Utc::now()));
        }
        for sess in &status.sessions {
            let now = chrono::Utc::now();
            let mins = |t: chrono::DateTime<chrono::Utc>| (now - t).num_minutes().max(0);
            println!(
                "session    {} {}@{} {} up {}m active {}",
                sess.identity,
                sess.project.as_deref().unwrap_or("?"),
                sess.machine.as_deref().unwrap_or("?"),
                format_context_tokens(sess.tokens),
                mins(sess.started_at),
                sess.last_activity
                    .map_or("never".into(), |t| format!("{}m ago", mins(t)))
            );
        }
        if let Some(h) = &status.orchestrator_hold {
            println!(
                "orchestrator: held ({}), since {}",
                h.reason.as_deref().unwrap_or("no reason given"),
                h.since.to_rfc3339()
            );
        }
        let waiting = if status.waiter_open {
            "waiting"
        } else {
            "no waiter"
        };
        match status.last_wake_at {
            Some(at) => println!(
                "wake       last delivered {}m ago; {waiting}",
                (chrono::Utc::now() - at).num_minutes().max(0)
            ),
            None => println!("wake       none delivered yet; {waiting}"),
        }
        for (state, count) in &status.agents_by_state {
            println!("  {state:<10} {count}");
        }
        if !status.merged_leftovers.is_empty() {
            println!(
                "merged     stopped agents whose branch has landed: {} (bridle agent rm <name> --delete-branch)",
                status.merged_leftovers.join(", ")
            );
        }
        for rl in &status.rate_limits {
            if is_known_rate_limit_window(&rl.window) {
                println!("  {:<10} {}", rl.window, format_utilization(rl.utilization));
            }
        }
    }
    Ok(())
}

pub fn read_text(
    text: &Option<String>,
    text_file: &Option<std::path::PathBuf>,
    name: &str,
) -> Result<String, CliError> {
    match (text, text_file) {
        (Some(t), _) => Ok(t.clone()),
        (None, Some(f)) => {
            if f.to_string_lossy() == "-" {
                std::io::read_to_string(std::io::stdin())
                    .context(format!("reading {} from stdin", name))
                    .map_err(CliError::from)
            } else {
                std::fs::read_to_string(f)
                    .with_context(|| format!("reading {} from {}", name, f.display()))
                    .map_err(CliError::from)
            }
        }
        (None, None) => Err(CliError::from(anyhow::anyhow!(
            "specify {} or use --{}-file",
            name,
            name.replace(' ', "-").to_lowercase()
        ))),
    }
}

/// Message and note text must say something: an empty one lands in an
/// inbox as noise (hx7t). The daemon refuses it too; this fails before the call.
pub(super) fn require_body(body: String) -> Result<String, CliError> {
    if body.trim().is_empty() {
        return Err(CliError::from(anyhow::anyhow!(
            "message text must not be empty"
        )));
    }
    Ok(body)
}

/// The sender's own daemon, when `--project` names a different one: mail for another daemon goes
/// through the sender's own outbox, never straight to the remote (3haz). `None` when there is no
/// `--project`, or no own daemon to hand it to (then the old direct send applies). A daemon found
/// by `$BRIDLE_URL` has no project in discovery, so it is asked; one that can't say is taken to be
/// the requested project, so an agent's `$BRIDLE_PROJECT` never turns a local send into mail (x56y).
pub(super) async fn own_daemon_for_other_project(
    cli: &Cli,
) -> Result<Option<(Client, String)>, CliError> {
    let Some(project) = cli.project.as_deref() else {
        return Ok(None);
    };
    let env = ProcessEnv;
    // A direct token for that project on this machine: talk to its daemon, not the outbox.
    if discovery::direct_local_access(
        &discovery::credentials_path(),
        &discovery::list_registry(),
        project,
        &env,
    )
    .is_some()
    {
        return Ok(None);
    }
    let Some((client, own_project)) = own_daemon(cli).await? else {
        return Ok(None);
    };
    if own_project.as_deref().is_none_or(|p| p == project) {
        return Ok(None);
    }
    Ok(Some((client, project.to_string())))
}

/// The caller's own daemon, ignoring `--project`, and its project when it can be learned.
async fn own_daemon(cli: &Cli) -> Result<Option<(Client, Option<String>)>, CliError> {
    let cwd = std::env::current_dir().context("current directory")?;
    let env = ProcessEnv;
    let Ok(own) = discovery::resolve_endpoint(cli.url.as_deref(), None, &cwd, &env) else {
        return Ok(None);
    };
    let token = discovery::resolve_token(
        cli.token.as_deref(),
        own.workspace.as_deref(),
        own.project.as_deref(),
        own.machine.as_deref(),
        &env,
        false,
    )?;
    let client =
        Client::new(own.url, token).with_advisor(std::env::var("BRIDLE_ADVISOR_NAME").ok());
    let own_project = match own.project {
        Some(p) => Some(p),
        None => client.status().await.ok().map(|s| s.daemon.project),
    };
    Ok(Some((client, own_project)))
}

/// A message id means something only on the daemon where the caller received it: every daemon
/// numbers its own, so P's `m-1221` is another message (br-n8eg). For `--reply-to` with a typed
/// `--project P`, `Some((own daemon, P))` when the message is in the caller's inbox there and its
/// sender is on P: the reply then goes through that daemon. A sender elsewhere is refused. `None`
/// leaves the send as it is: no other daemon is involved, or the caller received the id on P.
async fn reply_through_own_daemon(
    cli: &Cli,
    reply_to: Option<&str>,
) -> Result<Option<(Client, String)>, CliError> {
    let (Some(id), Some(project), true, None) =
        (reply_to, cli.project.as_deref(), cli.project_flag, &cli.url)
    else {
        return Ok(None);
    };
    let Some((own, own_project)) = own_daemon(cli).await? else {
        return Ok(None);
    };
    let own_project = match own_project {
        Some(p) => p,
        None => own.status().await?.daemon.project,
    };
    if own_project == project {
        return Ok(None);
    }
    let query = MessageQuery {
        to: Some("me".to_string()),
        id: Some(id.to_string()),
        ..Default::default()
    };
    if let Some(original) = own.list_messages(&query).await?.into_iter().next() {
        let origin = original.from_project.as_deref().unwrap_or(&own_project);
        if origin != project {
            return Err(CliError::Usage(format!(
                "nothing sent: message {id} (from {}) arrived on '{own_project}' and its sender \
                 is on '{origin}', not '{project}'. Reply with `bridle send --reply-to {id} \
                 <text>` (no --project); to write to '{project}' about something else, leave out \
                 --reply-to",
                original.from
            )));
        }
        return Ok(Some((own, project.to_string())));
    }
    // Not received here: only P's copy of the id will do, and only if it was sent to the caller.
    let there = match direct_client(project) {
        Some(c) => Ok(c),
        None => client_for(cli).await,
    };
    if let Ok(there) = there
        && !there.list_messages(&query).await?.is_empty()
    {
        return Ok(None);
    }
    Err(CliError::Usage(format!(
        "nothing sent: no message {id} in your inbox on '{own_project}', and none that can be \
         read on '{project}'. Check the id with `bridle inbox --all --json`"
    )))
}

/// `project`'s daemon on this machine with the caller's direct token for it, if there is one.
fn direct_client(project: &str) -> Option<Client> {
    let (url, token) = discovery::direct_local_access(
        &discovery::credentials_path(),
        &discovery::list_registry(),
        project,
        &ProcessEnv,
    )?;
    Some(Client::new(url, Some(token)).with_advisor(std::env::var("BRIDLE_ADVISOR_NAME").ok()))
}

/// For `ticket submit --project <other>` when the caller can't go there itself: an agent, whose
/// `$BRIDLE_TOKEN` is its own daemon's and is never sent elsewhere (br-5akm), hands it to that
/// daemon to forward. `None` when there is no such daemon to hand it to. Only asked after the
/// direct route has failed, so a caller with a way there keeps using it.
pub(crate) async fn own_daemon_to_forward_submit(
    cli: &Cli,
) -> Result<Option<(Client, String)>, CliError> {
    if !cli.project_flag
        || cli.url.is_some()
        || cli.token.is_some()
        || ProcessEnv.var("BRIDLE_URL").is_none()
        || ProcessEnv.var("BRIDLE_TOKEN").is_none()
    {
        return Ok(None);
    }
    own_daemon_for_other_project(cli).await
}

/// Mail to the orchestrator belongs on the machine's home project (br-7ytg): addressing another
/// local project is refused, with the command to use instead.
fn refuse_orchestrator_mail_off_home(cli: &Cli, to: &str) -> Result<(), CliError> {
    if to != "external:orchestrator" && to != "orchestrator" {
        return Ok(());
    }
    let Ok(project) = crate::project::resolve(cli) else {
        return Ok(());
    };
    let home = discovery::bridle_home();
    let remote = bridle_api::machines::MachineMap::load(&home)
        .ok()
        .is_some_and(|m| m.remote(&project).ok().flatten().is_some());
    match crate::home_project::send_refusal(&home, &project, remote) {
        Some(w) => Err(CliError::Usage(w)),
        None => Ok(()),
    }
}

/// With `--reply-to` the recipient may be left out, which shifts the one positional into the text
/// slot: `send --reply-to m-1 "text"`. Returns `(to, text)`; `to` is `None` for a routed reply.
pub(super) fn send_operands(
    to: &Option<String>,
    text: &Option<String>,
    text_file: &Option<std::path::PathBuf>,
    reply_to: &Option<String>,
) -> Result<(Option<String>, Option<String>), CliError> {
    match (to, text, text_file, reply_to) {
        (Some(t), None, None, Some(_)) => Ok((None, Some(t.clone()))),
        (None, _, _, Some(_)) => Ok((None, text.clone())),
        (None, _, _, None) => Err(CliError::Usage(
            "say who to send to (`bridle send <to> <text>`), or give `--reply-to <message id>` \
             to answer the sender of that message"
                .to_string(),
        )),
        (Some(_), ..) => Ok((to.clone(), text.clone())),
    }
}

/// What a daemon older than br-eupm answers to a send with `reply_to` and no `to`: it never
/// routes the reply. Current daemons say "(or `reply_to`, ...)" after it, so an exact match
/// means the daemon, not the request, is the problem (br-5gxp).
const BARE_TO_REQUIRED: &str = "`to` is required";

/// The error for a bare `--reply-to` the daemon could not route: names both versions and, when
/// the original can be read, the command that does work.
async fn stale_daemon_reply_error(client: &Client, reply_to: &str) -> CliError {
    let daemon = match client.health().await {
        Ok(h) => h.version,
        Err(_) => "unknown".to_string(),
    };
    let query = MessageQuery {
        id: Some(reply_to.to_string()),
        to: Some("me".to_string()),
        ..Default::default()
    };
    let command = match client.list_messages(&query).await {
        Ok(msgs) => msgs
            .iter()
            .find(|m| m.id == reply_to)
            .map(|m| format!("`bridle send {} --reply-to {reply_to} <text>`", m.from))
            .unwrap_or_else(|| format!("`bridle send <sender> --reply-to {reply_to} <text>`")),
        Err(_) => format!("`bridle send <sender> --reply-to {reply_to} <text>`"),
    };
    CliError::Other(anyhow::anyhow!(
        "the daemon at {} (version {daemon}, this CLI is {}) does not route a reply with no \
         recipient: it is an older build than this CLI, so restart it (`bridle daemon restart`). \
         Meanwhile name the recipient: {command}",
        client.base_url(),
        env!("CARGO_PKG_VERSION"),
    ))
}

/// The daemon holding message `id@project`: the caller's own, or `project`'s with the caller's
/// token there.
async fn holding_daemon(cli: &Cli, id: &str, project: &str) -> Result<Client, CliError> {
    if cli.project_flag && cli.project.as_deref() != Some(project) {
        return Err(CliError::Usage(format!(
            "nothing sent: `--reply-to {id}@{project}` already says where to reply; leave out \
             --project"
        )));
    }
    if let Some((own, own_project)) = own_daemon(cli).await.ok().flatten()
        && own_project.as_deref() == Some(project)
    {
        return Ok(own);
    }
    if let Some(there) = direct_client(project) {
        return Ok(there);
    }
    if cli.url.is_some() || ProcessEnv.var("BRIDLE_URL").is_some() {
        return Err(CliError::Usage(format!(
            "nothing sent: message {id} is held by '{project}', which this session is not \
             connected to; reply from a checkout without $BRIDLE_URL or --url"
        )));
    }
    let cwd = std::env::current_dir().context("current directory")?;
    let there = discovery::resolve_endpoint(None, Some(project), &cwd, &ProcessEnv)
        .map_err(anyhow::Error::from)?;
    let token = discovery::resolve_token(
        cli.token.as_deref(),
        there.workspace.as_deref(),
        there.project.as_deref(),
        there.machine.as_deref(),
        &ProcessEnv,
        false,
    )
    .map_err(anyhow::Error::from)?;
    Ok(Client::new(there.url, token).with_advisor(std::env::var("BRIDLE_ADVISOR_NAME").ok()))
}

pub(super) async fn send(cli: &Cli, args: &SendArgs) -> Result<(), CliError> {
    let (to, text) = send_operands(&args.to, &args.text, &args.text_file, &args.reply_to)?;
    let body = require_body(read_text(&text, &args.text_file, "text")?)?;
    // No `to`: the daemon routes the reply (to the message's sender, on the project it came from),
    // so none of the other-project handling below applies.
    if let Some(to) = &to {
        refuse_orchestrator_mail_off_home(cli, to)?;
    }
    // `m-0042@P` names the daemon that holds the message, so the send goes there and nowhere
    // else. A bare id means the caller's own daemon.
    let qualified = args
        .reply_to
        .as_deref()
        .and_then(bridle_api::address::split);
    let (reply_to, holder) = match qualified {
        Some((id, project)) => (
            Some(id.to_string()),
            Some(holding_daemon(cli, id, project).await?),
        ),
        None => (args.reply_to.clone(), None),
    };
    let reply_here = match holder {
        Some(_) => None,
        None => reply_through_own_daemon(cli, reply_to.as_deref()).await?,
    };
    let (other, reply_here) = match &to {
        _ if holder.is_some() => (None, None),
        Some(_) => match reply_here {
            Some(own) => (Some(own), None),
            None => (own_daemon_for_other_project(cli).await?, None),
        },
        None => (None, reply_here),
    };
    if let Some((own, project)) = other {
        let to = to.clone().unwrap_or_default();
        if args.task.is_some() {
            return Err(CliError::from(anyhow::anyhow!(
                "--task isn't supported for another project's daemon yet"
            )));
        }
        let queued = own
            .send_outbox(&bridle_api::types::OutboxSendRequest {
                project,
                to,
                body,
                kind: if args.question {
                    MessageKind::Question
                } else {
                    MessageKind::Note
                },
                when: match args.when {
                    WhenArg::Now => bridle_api::When::Now,
                    WhenArg::Idle => bridle_api::When::Idle,
                },
                reply_to: reply_to.clone(),
            })
            .await?;
        if cli.json {
            render::print_json(&queued)?;
        } else {
            let at = |to: &str| bridle_api::address::display(to, Some(&queued.project));
            let place = format!("{} -> {}", queued.id, at(&queued.to));
            match (queued.state.as_str(), queued.last_error.as_deref()) {
                ("delivered", _) => println!("delivered {place}"),
                ("failed", _) => {}
                (_, Some(why)) => println!("queued {place}; not delivered yet ({why}), retrying"),
                _ => println!("queued {place}"),
            }
            for to in &queued.no_waiter {
                println!("no waiter open for {}: not read yet", at(to));
            }
        }
        // Refused for good: say so with a failing exit, so the sender cannot miss it.
        if queued.state == "failed" {
            return Err(CliError::from(anyhow::anyhow!(
                "not delivered, refused for good ({}): {}",
                queued.id,
                queued.last_error.as_deref().unwrap_or("no reason given")
            )));
        }
        return Ok(());
    }
    let direct = cli
        .project
        .as_deref()
        .filter(|_| to.is_some())
        // Not client_for: $BRIDLE_URL would send it to the own daemon.
        .and_then(direct_client);
    let client = match holder.or(reply_here.map(|(own, _)| own)).or(direct) {
        Some(c) => c,
        None => client_for(cli).await?,
    };
    let req = SendRequest {
        to,
        body,
        kind: if args.question {
            MessageKind::Question
        } else {
            MessageKind::Note
        },
        when: match args.when {
            WhenArg::Now => bridle_api::When::Now,
            WhenArg::Idle => bridle_api::When::Idle,
        },
        reply_to: reply_to.clone(),
        task: args.task.clone(),
    };
    let msgs = match client.send(&req).await {
        Err(bridle_api::ClientError::Api { code, message, .. })
            if req.to.is_none() && code == "bad_request" && message == BARE_TO_REQUIRED =>
        {
            return Err(stale_daemon_reply_error(
                &client,
                req.reply_to.as_deref().unwrap_or_default(),
            )
            .await);
        }
        other => other?,
    };
    if cli.json {
        render::print_json(&msgs)?;
    } else {
        for msg in &msgs {
            let to = msg.to_address.as_deref().unwrap_or(&msg.to);
            println!("sent {} -> {to}", msg.id);
            if let Some(note) = &msg.recipient_note {
                println!("{note}");
            }
        }
    }
    Ok(())
}

pub(super) async fn inbox(cli: &Cli, args: &InboxArgs) -> Result<(), CliError> {
    match &args.action {
        Some(InboxAction::Show(show_args)) => inbox_show(cli, show_args).await,
        Some(InboxAction::Read(read_args)) => inbox_read(cli, read_args).await,
        Some(InboxAction::Unread(args)) => inbox_unread(cli, args).await,
        None => inbox_list(cli, args).await,
    }
}

pub(super) async fn inbox_list(cli: &Cli, args: &InboxArgs) -> Result<(), CliError> {
    // `--mark-read` writes (POST /v1/messages/{id}/read), but inbox is
    // overwhelmingly a read command, so it gets the same anonymous-read
    // tolerance; `--mark-read` under `$CLAUDECODE` with no token still fails,
    // just from the daemon's 401 rather than a client-side check.
    let client = client_for_read(cli).await?;
    let query = MessageQuery {
        to: Some("me".to_string()),
        unread: !args.all,
        // The daemon marks what it lists read for an agent or external principal (what reaches
        // them is read) and ignores this for the human, whose reads are explicit.
        mark_read: true,
        ..Default::default()
    };
    let messages = client.list_messages(&query).await?;
    if args.mark_read {
        for m in &messages {
            client.mark_read(&m.id).await?;
        }
    }
    // Open questions aren't messages "to me": any task's open question is
    // relevant to whoever might answer it, so this lists every one rather
    // than filtering by recipient (there's no per-question recipient to
    // filter on — see docs/design/coordination.md, "Messages").
    let questions = client.list_open_questions().await?;
    if cli.json {
        render::print_json(&serde_json::json!({
            "messages": messages,
            "open_questions": questions,
        }))?;
    } else if messages.is_empty() && questions.is_empty() {
        println!("inbox empty");
    } else {
        for m in &messages {
            let kind = serde_json::to_value(m.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let from = m.from_address.as_deref().unwrap_or(&m.from);
            match &m.answered_by {
                Some(by) => {
                    let line = m.answered_line.as_deref().unwrap_or_default();
                    println!("{} [{kind}] from {from}: answered by {by}: {line}", m.id);
                }
                None => println!("{} [{kind}] from {from}: {}", m.id, m.body),
            }
            if let Some(line) = bridle_api::address::reply_line(m) {
                println!("    {line}");
            }
        }
        for q in &questions {
            let age = Utc::now() - q.asked_at;
            println!(
                "{} [question] from {}: {} ({})",
                q.task_id,
                q.asked_by,
                q.body,
                format_age(age)
            );
        }
    }
    Ok(())
}

/// The message address a `--for` / `--to` spelling means: roles get `external:`.
fn principal_address(raw: &str) -> String {
    match raw {
        "aide" | "advisor" | "orchestrator" => format!("external:{raw}"),
        other => other.to_string(),
    }
}

/// The channel fields of one audit event, as `via waiter (pid 12, session 34)`.
fn via(ev: &Event) -> String {
    let channel = ev.data["channel"].as_str().unwrap_or("?");
    let mut extra = Vec::new();
    if let Some(pid) = ev.data["pid"].as_u64() {
        extra.push(format!("pid {pid}"));
    }
    if let Some(session) = ev.data["session"].as_str() {
        extra.push(format!("session {session}"));
    }
    if extra.is_empty() {
        channel.to_string()
    } else {
        format!("{channel} ({})", extra.join(", "))
    }
}

/// `bridle message list`: recent messages for me or another principal. Headers only unless they
/// are my own: a display rule of the CLI, not a boundary (the HTTP route returns bodies).
pub(super) async fn messages(cli: &Cli, args: &MessagesArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let me = client.status().await?.principal;
    let own = match args.for_.as_deref() {
        None => true,
        Some(f) => {
            let f = principal_address(f);
            f == me || format!("agent:{f}") == me
        }
    };
    let to = if own {
        "me".to_string()
    } else {
        principal_address(args.for_.as_deref().unwrap_or_default())
    };
    let since_secs = match &args.since {
        Some(s) => Some(
            super::usage::parse_duration(s)
                .filter(|d| d.num_seconds() >= 0)
                .ok_or_else(|| CliError::Other(anyhow::anyhow!("bad --since: {s:?} (try 30m)")))?
                .num_seconds() as u64,
        ),
        None => None,
    };
    let msgs = client
        .list_messages(&MessageQuery {
            to: Some(to.clone()),
            limit: Some(args.last),
            since_secs,
            ..Default::default()
        })
        .await?;
    let events = client
        .events(&EventQuery {
            kind: Some("message.".to_string()),
            to: Some(to),
            limit: Some(5000),
            ..Default::default()
        })
        .await?;
    // The last event of a kind for a message wins: a re-delivery replaces the earlier channel.
    let channel_of = |id: &str, kind: &str| {
        events
            .iter()
            .rev()
            .find(|e| e.kind == kind && e.data["message"] == id)
    };
    let stamp = |t: Option<chrono::DateTime<Utc>>| {
        t.map_or("-".to_string(), |t| {
            t.with_timezone(&Local).format("%m-%d %H:%M:%S").to_string()
        })
    };
    let mut rows = Vec::new();
    for m in &msgs {
        let sent = channel_of(&m.id, event_kind::MESSAGE_SENT);
        let delivered = channel_of(&m.id, event_kind::MESSAGE_DELIVERED);
        let read = channel_of(&m.id, event_kind::MESSAGE_READ);
        if cli.json {
            rows.push(serde_json::json!({
                "id": m.id,
                "from": m.from,
                "from_address": m.from_address,
                "reply_id": m.reply_id,
                "to": m.to,
                "kind": m.kind,
                "state": m.state,
                "sent_at": m.created_at,
                "delivered_at": m.delivered_at,
                "read_at": m.read_at,
                "sent_via": sent.map(via),
                "delivered_via": delivered.map(via),
                "read_via": read.map(via),
                "read_by": read.map(|e| e.actor.clone()),
                "body": own.then_some(&m.body),
            }));
            continue;
        }
        println!(
            "{} from {} sent {} delivered {} read {}",
            m.id,
            m.from_address.as_deref().unwrap_or(&m.from),
            stamp(Some(m.created_at)),
            stamp(m.delivered_at),
            stamp(m.read_at)
        );
        let mut how = Vec::new();
        if let Some(e) = sent {
            how.push(format!("sent via {}", via(e)));
        }
        if let Some(e) = delivered {
            how.push(format!("delivered via {}", via(e)));
        }
        if let Some(e) = read {
            how.push(format!("read via {}", via(e)));
        }
        if !how.is_empty() {
            println!("    {}", how.join("; "));
        }
        if own {
            println!("    {}", m.body.lines().next().unwrap_or_default());
            if let Some(line) = bridle_api::address::reply_line(m) {
                println!("    {line}");
            }
        }
    }
    if cli.json {
        render::print_json(&rows)?;
    } else if msgs.is_empty() {
        println!("no messages");
    }
    Ok(())
}

pub(super) async fn inbox_show(cli: &Cli, args: &InboxShowArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let query = MessageQuery {
        to: Some("me".to_string()),
        id: Some(args.id.clone()),
        mark_read: true,
        ..Default::default()
    };
    let messages = client.list_messages(&query).await?;
    let message = messages
        .iter()
        .find(|m| m.id == args.id)
        .ok_or_else(|| CliError::Other(anyhow::anyhow!("message {} not found", args.id)))?;

    if cli.json {
        render::print_json(message)?;
    } else {
        let kind = serde_json::to_value(message.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let local_time = message.created_at.with_timezone(&Local);
        println!(
            "From: {}",
            message.from_address.as_deref().unwrap_or(&message.from)
        );
        println!("Kind: {}", kind);
        println!("Time: {}", local_time.format("%Y-%m-%d %H:%M:%S %Z"));
        if let Some(reply_to) = &message.reply_to {
            println!("Reply-To: {}", reply_to);
        }
        if let Some(by) = &message.answered_by {
            println!(
                "Answered by: {by} ({})",
                message.answered_reply.as_deref().unwrap_or("?")
            );
        }
        println!();
        println!("{}", message.body);
        println!();
        // A daemon from before br-rvqg says nothing about replying: the bare id still works.
        match bridle_api::address::reply_line(message) {
            Some(line) => println!("{line}"),
            None if message.from_address.is_none() => println!(
                "Reply with: bridle send --reply-to {} \"<text>\"",
                message.id
            ),
            None => {}
        }
    }

    if args.mark_read {
        client.mark_read(&message.id).await?;
    }

    Ok(())
}

pub(super) async fn inbox_read(cli: &Cli, args: &InboxReadArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    for id in &args.ids {
        client.mark_read(id).await?;
    }
    if cli.json {
        render::print_json(&serde_json::json!({
            "marked_read": args.ids,
        }))?;
    } else {
        for id in &args.ids {
            println!("marked {} read", id);
        }
    }
    Ok(())
}

pub(super) async fn inbox_unread(cli: &Cli, args: &InboxReadArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    for id in &args.ids {
        client.mark_unread(id).await?;
    }
    if cli.json {
        render::print_json(&serde_json::json!({
            "marked_unread": args.ids,
        }))?;
    } else {
        for id in &args.ids {
            println!("marked {} unread", id);
        }
    }
    Ok(())
}

pub(super) async fn events(cli: &Cli, args: &EventsArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    if args.follow {
        let mut stream = Box::pin(client.events_stream(args.since));
        while let Some(item) = stream.next().await {
            let ev: Event = item?;
            if matches(&ev, args) {
                print_event(cli, &ev)?;
            }
        }
        Ok(())
    } else {
        let query = EventQuery {
            since: args.since,
            agent: args.agent.clone(),
            kind: args.kind.clone(),
            limit: None,
            message: args.message.clone(),
            to: args.to.as_deref().map(principal_address),
        };
        let events = client.events(&query).await?;
        if cli.json {
            render::print_json(&events)?;
        } else {
            for ev in &events {
                println!("{}", render::render_event_line(ev));
            }
        }
        Ok(())
    }
}

pub(super) fn matches(ev: &Event, args: &EventsArgs) -> bool {
    if let Some(agent) = &args.agent
        && ev.agent.as_deref() != Some(agent.as_str())
    {
        return false;
    }
    if let Some(kind) = &args.kind
        && !ev.kind.starts_with(kind.as_str())
    {
        return false;
    }
    true
}

pub(super) fn print_event(cli: &Cli, ev: &Event) -> Result<(), CliError> {
    if cli.json {
        render::print_json(ev)?;
    } else {
        println!("{}", render::render_event_line(ev));
    }
    Ok(())
}

/// Blocks on the SSE stream (no polling) until the task's state condition or,
/// with `--or-message`, a message to the caller. The cursor is taken before
/// the initial reads so an event landing in between is replayed, not missed.
pub(super) async fn wait(cli: &Cli, args: &WaitArgs) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let cursor = client
        .events(&EventQuery {
            limit: Some(1),
            ..Default::default()
        })
        .await?
        .last()
        .map_or(0, |e| e.seq);
    let task = client.get_task(&args.task).await?;
    if args.until == Some(task.state) {
        return wait_done(cli, "state", &task.id, Some(task.state.as_str()), None);
    }
    let me = if args.or_message {
        let unread = client
            .list_messages(&MessageQuery {
                to: Some("me".to_string()),
                unread: true,
                limit: Some(1),
                ..Default::default()
            })
            .await?;
        if let Some(m) = unread.first() {
            return wait_done(cli, "message", &task.id, None, Some(&m.id));
        }
        Some(client.status().await?.principal)
    } else {
        None
    };

    let watch = async {
        let mut stream = Box::pin(client.events_stream(Some(cursor)));
        while let Some(item) = stream.next().await {
            let ev: Event = item?;
            if ev.kind == event_kind::TASK_STATE && ev.data["task"] == task.id.as_str() {
                let to = ev.data["to"].as_str().unwrap_or_default().to_string();
                if args.until.is_none_or(|u| u.as_str() == to) {
                    return wait_done(cli, "state", &task.id, Some(&to), None);
                }
            } else if let Some(me) = &me
                && ev.kind == event_kind::MESSAGE_SENT
                && ev.data["to"] == me.as_str()
            {
                let id = ev.data["message"].as_str().unwrap_or_default().to_string();
                return wait_done(cli, "message", &task.id, None, Some(&id));
            }
        }
        Err(CliError::Other(anyhow::anyhow!("event stream ended")))
    };
    let Some(secs) = args.timeout else {
        return watch.await;
    };
    match tokio::time::timeout(std::time::Duration::from_secs(secs), watch).await {
        Ok(r) => r,
        Err(_) => {
            if cli.json {
                render::print_json(&serde_json::json!({"result": "timeout", "task": task.id}))?;
            }
            Err(CliError::Timeout(format!(
                "timed out after {secs}s waiting on {}",
                task.id
            )))
        }
    }
}

pub(super) fn wait_done(
    cli: &Cli,
    result: &str,
    task: &str,
    state: Option<&str>,
    message: Option<&str>,
) -> Result<(), CliError> {
    if cli.json {
        render::print_json(&serde_json::json!({
            "result": result, "task": task, "state": state, "message": message,
        }))?;
    } else if let Some(m) = message {
        println!("message {m} arrived (waiting on {task})");
    } else {
        println!("{task} is {}", state.unwrap_or_default());
    }
    Ok(())
}

pub(super) async fn tui(cli: &Cli) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    bridle_tui::run(client).await?;
    Ok(())
}

/// The project a `token create`/`revoke` acted on: `--project`, or the cwd's daemon.
pub(super) async fn token_project(cli: &Cli) -> Result<Option<String>, CliError> {
    Ok(super::target::resolve(cli).await?.endpoint.project)
}

/// `bridle token pair` and its helpers (token_pair.rs). None of them print a token except
/// `pair-mint`, whose stdout is the broker's input.
async fn token_pair(cli: &Cli, action: &TokenAction) -> Result<(), CliError> {
    use crate::token_pair as tp;
    let project = || {
        cli.project
            .clone()
            .context("this helper needs --project")
            .map_err(CliError::Other)
    };
    match action {
        TokenAction::Pair {
            machines,
            projects,
            roles,
            tokens,
            rotate,
            dry_run,
        } => {
            // Agents never pair (their deny list also covers it); the daemon checks the
            // human on every mint.
            for var in ["BRIDLE_AS", "BRIDLE_AGENT_ID", "CLAUDECODE"] {
                if std::env::var_os(var).is_some() {
                    return Err(CliError::Other(anyhow::anyhow!(
                        "bridle token pair is human-only: run it from your own terminal (${var} is set)"
                    )));
                }
            }
            let map = bridle_api::machines::MachineMap::load(&discovery::bridle_home())
                .map_err(|e| CliError::Other(e.into()))?;
            let fleet = tp::Fleet::from_config(&map);
            let opts = tp::Options {
                machines: machines.clone(),
                projects: projects.clone(),
                roles: roles.clone(),
                tokens: tokens.clone(),
                rotate: *rotate,
                dry_run: *dry_run,
            };
            let ok = tokio::task::spawn_blocking(move || {
                tp::pair(&opts, &fleet, &tp::Exec, &mut std::io::stdout())
            })
            .await
            .map_err(|e| CliError::Other(e.into()))?
            .map_err(|e| CliError::Other(anyhow::anyhow!(e)))?;
            if !ok {
                return Err(CliError::Other(anyhow::anyhow!(
                    "some tokens could not be paired (see above); run again to fill the gaps"
                )));
            }
            if let ([p], false) = (projects.as_slice(), dry_run) {
                crate::project_setup::print_next_for(cli, p, None).await;
            }
        }
        TokenAction::Check {
            machines,
            projects,
            roles,
            tokens,
            json,
        } => {
            let map = bridle_api::machines::MachineMap::load(&discovery::bridle_home())
                .map_err(|e| CliError::Other(e.into()))?;
            let fleet = tp::Fleet::from_config(&map);
            let opts = tp::Options {
                machines: machines.clone(),
                projects: projects.clone(),
                roles: roles.clone(),
                tokens: tokens.clone(),
                ..Default::default()
            };
            let json = *json;
            let ok = tokio::task::spawn_blocking(move || {
                tp::check(&opts, &fleet, &tp::Exec, &mut std::io::stdout(), json)
            })
            .await
            .map_err(|e| CliError::Other(e.into()))?
            .map_err(|e| CliError::Other(anyhow::anyhow!(e)))?;
            if !ok {
                return Err(CliError::Other(anyhow::anyhow!(
                    "some tokens are refused or could not be checked (see above)"
                )));
            }
        }
        TokenAction::PairProjects => {
            for d in discovery::list_registry() {
                if let Some(port) = d
                    .url
                    .rsplit(':')
                    .next()
                    .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
                {
                    // Whether the project takes part in peer tokens (`[mail] peers`).
                    let peers = bridle_daemon::config::Config::load(Path::new(&d.repo))
                        .map(|c| c.mail_peers)
                        .unwrap_or(true);
                    println!("{} {port} {peers}", d.project);
                }
            }
        }
        TokenAction::PairCheck {
            role,
            machine,
            home,
        } => {
            let project = project()?;
            let token = discovery::credential(
                &discovery::credentials_path(),
                role,
                machine.as_deref(),
                &project,
            )
            .map_err(|e| CliError::Other(e.into()))?
            .context("no entry")?;
            let url = match &cli.url {
                Some(u) => u.clone(),
                None => {
                    discovery::resolve_endpoint(None, Some(&project), Path::new("."), &ProcessEnv)
                        .map_err(|e| CliError::Unreachable(e.to_string()))?
                        .url
                }
            };
            let status = Client::new(url, Some(token)).status().await?;
            // A visitor token (held for a daemon on another machine) without a home keeps its
            // replies on the daemon's side: not working, so the broker re-mints it (br-eurm).
            if machine.is_none() && status.principal.contains('@') {
                return Err(CliError::Other(anyhow::anyhow!(
                    "a token on the holder's own machine must be direct, this is {}",
                    status.principal
                )));
            }
            if (machine.is_some() || home.is_some()) && status.visitor_home.is_none() {
                return Err(CliError::Other(anyhow::anyhow!(
                    "visitor token has no home"
                )));
            }
            if let Some(want) = home
                && status.visitor_home.as_deref() != Some(want.as_str())
            {
                return Err(CliError::Other(anyhow::anyhow!(
                    "visitor token's home is {:?}, not {want}",
                    status.visitor_home
                )));
            }
        }
        TokenAction::PairMint {
            role,
            for_machine,
            home,
            direct,
        } => {
            let client = client_for(cli).await?;
            let name = match (for_machine, direct) {
                (Some(m), false) => format!("{role}@{m}"),
                _ => role.clone(),
            };
            // One active token per principal: drop any old one (it may not exist).
            let _ = client.revoke_token(&name).await;
            let created = client
                .create_token(&TokenCreateRequest {
                    name: role.clone(),
                    machine: if *direct { None } else { for_machine.clone() },
                    home: home.clone(),
                })
                .await?;
            // A direct token with a home replaces the holder's visitor token from an earlier
            // pair. Revoked only after the mint worked: a failed mint must not leave no token.
            if let (true, Some(m)) = (*direct, for_machine) {
                let _ = client.revoke_token(&format!("{role}@{m}")).await;
            }
            println!("{}", created.token);
        }
        TokenAction::PairStore { role, machine } => {
            let project = project()?;
            let mut token = String::new();
            std::io::stdin()
                .read_line(&mut token)
                .context("read the token from stdin")?;
            let token = token.trim();
            if token.is_empty() {
                return Err(CliError::Other(anyhow::anyhow!("no token on stdin")));
            }
            discovery::store_credential_on(
                &discovery::credentials_path(),
                role,
                machine.as_deref(),
                &project,
                token,
            )
            .map_err(|e| CliError::Other(e.into()))?;
        }
        TokenAction::PairPeerHeld => {
            let project = project()?;
            discovery::peer_token(&discovery::credentials_path(), &project)
                .map_err(|e| CliError::Other(e.into()))?
                .context("no peer entry")?;
        }
        TokenAction::PairPeerActive { sender } => {
            let client = client_for(cli).await?;
            let name = format!("peer:{sender}");
            let live = peer_token_live(&client.list_tokens().await?, &name);
            if !live {
                return Err(CliError::Other(anyhow::anyhow!("no live {name}")));
            }
        }
        TokenAction::PairPeerMint { sender } => {
            let client = client_for(cli).await?;
            let created = client
                .create_peer_token(&bridle_api::types::PeerTokenCreateRequest {
                    machine: sender.clone(),
                    // Pair only mints when the entry is missing, broken or being rotated.
                    replace: true,
                })
                .await?;
            println!("{}", created.token);
        }
        _ => unreachable!("not a pair action"),
    }
    Ok(())
}

/// A peer token's `name` is the bare machine; `peer:<machine>` is its principal id (br-378y).
fn peer_token_live(tokens: &[bridle_api::types::TokenInfo], principal: &str) -> bool {
    tokens
        .iter()
        .any(|t| t.principal == principal && !t.revoked)
}

pub(super) async fn token(cli: &Cli, args: &TokenArgs) -> Result<(), CliError> {
    if matches!(
        args.action,
        TokenAction::Pair { .. }
            | TokenAction::Check { .. }
            | TokenAction::PairProjects
            | TokenAction::PairCheck { .. }
            | TokenAction::PairMint { .. }
            | TokenAction::PairStore { .. }
            | TokenAction::PairPeerHeld
            | TokenAction::PairPeerActive { .. }
            | TokenAction::PairPeerMint { .. }
    ) {
        return token_pair(cli, &args.action).await;
    }
    let client = if matches!(args.action, TokenAction::List) {
        client_for_read(cli).await?
    } else {
        client_for(cli).await?
    };
    match &args.action {
        TokenAction::Create {
            name: None,
            peer: Some(machine),
            ..
        } => {
            let created = client
                .create_peer_token(&bridle_api::types::PeerTokenCreateRequest {
                    machine: machine.clone(),
                    replace: false,
                })
                .await?;
            if cli.json {
                render::print_json(&created)?;
            } else {
                println!("{}", created.token);
                eprintln!(
                    "principal {} - this token is shown once; paste it under [peer] in the \
                     sending daemon's credentials.toml, keyed by this project",
                    created.principal
                );
            }
        }
        TokenAction::Create {
            name,
            machine,
            home,
            print,
            ..
        } => {
            let name = name.clone().context("a token needs a name or --peer")?;
            let created = client
                .create_token(&TokenCreateRequest {
                    name: name.clone(),
                    machine: machine.clone(),
                    home: home.clone(),
                })
                .await?;
            // Stored for the project this command talked to, so the token never has
            // to be seen; with no project (daemon found by URL) it's printed as before.
            // A visitor's token is for another machine's credentials.toml, so it is never
            // saved here.
            let project = if machine.is_some() {
                None
            } else {
                token_project(cli).await?
            };
            let stored_in = match project {
                Some(project) => {
                    let path = discovery::credentials_path();
                    discovery::store_credential(&path, &name, &project, &created.token).map_err(
                        |e| {
                            CliError::Other(anyhow::anyhow!(
                                "token created but not saved (it is shown once): {e}: {}",
                                created.token
                            ))
                        },
                    )?;
                    Some((path, project))
                }
                None => None,
            };
            if cli.json {
                render::print_json(&created)?;
            } else if let Some((path, project)) = stored_in {
                println!(
                    "principal {}: token for project {project} saved in {}",
                    created.principal,
                    path.display()
                );
                if *print {
                    println!("{}", created.token);
                }
            } else {
                println!("{}", created.token);
                eprintln!(
                    "principal {} — this token is shown once; store it now",
                    created.principal
                );
            }
        }
        TokenAction::List => {
            let tokens = client.list_tokens().await?;
            if cli.json {
                render::print_json(&tokens)?;
            } else if tokens.is_empty() {
                println!("no external tokens");
            } else {
                println!("{:<20} {:<26} REVOKED", "NAME", "CREATED");
                for t in &tokens {
                    println!(
                        "{:<20} {:<26} {}",
                        t.name,
                        t.created_at.to_rfc3339(),
                        t.revoked
                    );
                }
            }
        }
        TokenAction::Revoke { name } => {
            client.revoke_token(name).await?;
            println!("revoked {name}");
            if let Some(project) = token_project(cli).await? {
                let path = discovery::credentials_path();
                if discovery::remove_credential(&path, name, &project)
                    .map_err(|e| CliError::Other(e.into()))?
                {
                    println!(
                        "removed its entry for project {project} from {}",
                        path.display()
                    );
                }
            }
        }
        TokenAction::Pair { .. }
        | TokenAction::Check { .. }
        | TokenAction::PairProjects
        | TokenAction::PairCheck { .. }
        | TokenAction::PairMint { .. }
        | TokenAction::PairStore { .. }
        | TokenAction::PairPeerHeld
        | TokenAction::PairPeerActive { .. }
        | TokenAction::PairPeerMint { .. } => unreachable!("handled by token_pair"),
    }
    Ok(())
}

pub(super) fn probe_line(r: &ProbeResult) -> String {
    match r.outcome {
        ProbeOutcome::Clean => format!("{} merges cleanly into {}", r.branch, r.against),
        ProbeOutcome::Conflict => format!(
            "textual conflict of {} with {}: {}",
            r.branch,
            r.against,
            r.paths.join(", ")
        ),
        ProbeOutcome::Unsupported => "unsupported git: merge probe needs git 2.38 or newer".into(),
    }
}

pub(super) async fn probe(cli: &Cli, args: &ProbeArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    let r = client
        .probe(&ProbeRequest {
            target: args.target.clone(),
            branch: args.branch.clone(),
        })
        .await?;
    if cli.json {
        render::print_json(&r)?;
    } else {
        println!("{}", probe_line(&r));
    }
    if r.outcome == ProbeOutcome::Conflict {
        return Err(CliError::Other(anyhow::anyhow!("merge conflict")));
    }
    Ok(())
}

pub(super) async fn port(cli: &Cli, args: &PortArgs) -> Result<(), CliError> {
    let client = client_for(cli).await?;
    match &args.action {
        PortAction::Alloc(a) => {
            let p = client
                .alloc_port(&AllocPortRequest {
                    pid: a.pid,
                    label: a.label.clone(),
                })
                .await?;
            if cli.json {
                render::print_json(&p)?;
            } else {
                println!("{}", p.port);
            }
        }
        PortAction::Release(a) => {
            let p = client.release_port(a.port).await?;
            if cli.json {
                render::print_json(&p)?;
            } else {
                println!("released {}", p.port);
            }
        }
        PortAction::List => {
            let list = client.list_ports().await?;
            if cli.json {
                render::print_json(&list)?;
            } else if list.is_empty() {
                println!("no ports allocated");
            } else {
                for p in &list {
                    println!(
                        "{:<6} {:<14} {:<10} {:<7} {}",
                        p.port,
                        p.agent,
                        p.task.as_deref().unwrap_or("-"),
                        p.pid.map(|n| n.to_string()).unwrap_or_else(|| "-".into()),
                        p.label.as_deref().unwrap_or("")
                    );
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod require_body_tests {
    use super::require_body;

    #[test]
    fn rejects_empty_and_whitespace_only() {
        assert!(require_body(String::new()).is_err());
        assert!(require_body(" \n\t".to_string()).is_err());
        assert_eq!(require_body("hi".to_string()).unwrap(), "hi");
    }
}

/// The status line of a drain: `upgrade <sha> draining; waiting on <agents mid-turn>`, or
/// `restart draining; ...` for a plain restart.
fn drain_line(upgrade: Option<&str>, waiting_on: &[String]) -> String {
    let what = match upgrade {
        Some(sha) => format!("upgrade {sha}"),
        None => "restart".to_string(),
    };
    let on = if waiting_on.is_empty() {
        "a spawning agent".to_string()
    } else {
        waiting_on.join("; ")
    };
    format!("{what} draining; waiting on {on}")
}

#[cfg(test)]
mod drain_tests {
    use super::drain_line;

    #[test]
    fn the_drain_status_line_names_the_commit_and_the_agents_mid_turn() {
        let on = ["w1".to_string(), "w2".to_string()];
        assert_eq!(
            drain_line(Some("abc1234"), &on),
            "upgrade abc1234 draining; waiting on w1; w2"
        );
        assert_eq!(
            drain_line(None, &on[..1]),
            "restart draining; waiting on w1"
        );
    }
}

/// `outbox nuc 3 queued, unreachable 2h (why)`: one destination's queue in `bridle status`.
fn outbox_line(peer: &bridle_api::types::OutboxPeer, now: chrono::DateTime<Utc>) -> String {
    let secs = (now - peer.oldest_queued_at).num_seconds().max(0) as u64;
    let mut line = format!(
        "outbox     {} {} queued, unreachable {}",
        peer.project,
        peer.queued,
        format_duration_secs(secs)
    );
    if let Some(why) = &peer.last_error {
        line.push_str(&format!(" ({why})"));
    }
    line
}

/// The stage a message is in, as the sender thinks of it: `queued` (still in the sender's
/// outbox), `arrived` (stored on the recipient's daemon, recipient not yet woken), `delivered`
/// (the recipient received it; also read, for now: Q4 of 3haz).
fn mail_stage(state: bridle_api::types::MessageState) -> &'static str {
    use bridle_api::types::MessageState::*;
    match state {
        Pending | Held | Written => "arrived",
        Delivered | Read => "delivered",
        Dropped => "dropped",
    }
}

/// `bridle message show <id>`: where a message has got to. `o-` ids are mail to another daemon,
/// asked of the sender's own daemon; `m-` ids are on this daemon.
pub(super) async fn message(cli: &Cli, args: &MessageArgs) -> Result<(), CliError> {
    let MessageAction::Show(show) = &args.action else {
        unreachable!("normalize forwards the other message actions")
    };
    let client = client_for_read(cli).await?;
    if show.id.starts_with("o-") {
        let e = client.outbox_entry(&show.id).await?;
        if cli.json {
            return Ok(render::print_json(&e)?);
        }
        println!("{} to {} on '{}': {}", e.id, e.to, e.project, e.state);
        println!("  queued    {}", e.queued_at.to_rfc3339());
        if let Some(at) = e.arrived_at {
            println!("  arrived   {}", at.to_rfc3339());
        }
        if !e.remote_ids.is_empty() {
            println!("  there as  {}", e.remote_ids.join(", "));
        }
        if let Some(why) = e.last_error {
            println!("  last error: {why} ({} tries)", e.attempts);
        }
        return Ok(());
    }
    let msg = client
        .list_messages(&MessageQuery {
            id: Some(show.id.clone()),
            ..Default::default()
        })
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| CliError::Other(anyhow::anyhow!("no message {}", show.id)))?;
    if cli.json {
        return Ok(render::print_json(&serde_json::json!({
            "id": msg.id,
            "from": msg.from,
            "from_address": msg.from_address,
            "reply_id": msg.reply_id,
            "to": msg.to,
            "state": mail_stage(msg.state),
        }))?);
    }
    println!(
        "{} from {} to {}: {}",
        msg.id,
        msg.from_address.as_deref().unwrap_or(&msg.from),
        msg.to_address.as_deref().unwrap_or(&msg.to),
        mail_stage(msg.state)
    );
    if let Some(line) = bridle_api::address::reply_line(&msg) {
        println!("{line}");
    }
    Ok(())
}

/// `bridle recipients`: who this session can message, and how to reach another daemon.
pub(super) async fn recipients(cli: &Cli) -> Result<(), CliError> {
    let client = client_for_read(cli).await?;
    let here = client.recipients().await?;
    let machines = bridle_api::machines::MachineMap::load(&discovery::bridle_home())
        .map(|m| m.projects.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let mut daemons: Vec<String> = discovery::list_registry()
        .into_iter()
        .map(|d| d.project)
        .chain(machines)
        .collect();
    daemons.sort();
    daemons.dedup();
    if cli.json {
        return Ok(render::print_json(
            &serde_json::json!({"here": here, "daemons": daemons}),
        )?);
    }
    println!("On this daemon (bridle send <address> TEXT):");
    for r in &here {
        println!("  {:<40} {}", r.address, r.kind);
    }
    println!("On another daemon (bridle send <name>@<project> TEXT):");
    for d in &daemons {
        println!("  {d}");
    }
    println!(
        "Mail to another daemon goes through this one's outbox and is retried until it arrives; \
         `bridle message show <id>` says how far it got."
    );
    Ok(())
}

#[cfg(test)]
mod outbox_line_tests {
    use super::*;

    #[test]
    fn the_status_line_names_the_peer_count_age_and_reason() {
        let now = Utc::now();
        let peer = bridle_api::types::OutboxPeer {
            project: "nuc".to_string(),
            queued: 3,
            oldest_queued_at: now - chrono::Duration::hours(2),
            last_error: Some("connection refused".to_string()),
        };
        let line = outbox_line(&peer, now);
        assert!(
            line.starts_with("outbox     nuc 3 queued, unreachable 2h"),
            "{line}"
        );
        assert!(line.ends_with("(connection refused)"), "{line}");
    }
}

#[cfg(test)]
mod peer_token_tests {
    use super::peer_token_live;
    use bridle_api::types::TokenInfo;

    fn info(principal: &str, name: &str, revoked: bool) -> TokenInfo {
        TokenInfo {
            principal: principal.into(),
            name: name.into(),
            created_at: chrono::Utc::now(),
            revoked,
        }
    }

    #[test]
    fn a_live_peer_token_is_found_by_principal_not_name() {
        let t = [info("peer:dalek", "dalek", false)];
        assert!(peer_token_live(&t, "peer:dalek"));
        assert!(!peer_token_live(&t, "peer:vesta"));
        assert!(!peer_token_live(
            &[info("peer:dalek", "dalek", true)],
            "peer:dalek"
        ));
    }
}

#[cfg(test)]
mod send_operand_tests {
    use super::send_operands;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn a_reply_may_leave_out_the_recipient() {
        // `send --reply-to m-1 "text"`: the one positional is the text.
        assert_eq!(
            send_operands(&s("text"), &None, &None, &s("m-1")).expect("ok"),
            (None, s("text"))
        );
        // With a file for the text, nothing is positional.
        let file = Some(std::path::PathBuf::from("f"));
        assert_eq!(
            send_operands(&None, &None, &file, &s("m-1")).expect("ok"),
            (None, None)
        );
    }

    #[test]
    fn an_explicit_recipient_wins_and_a_bare_send_needs_one() {
        assert_eq!(
            send_operands(&s("w1"), &s("hi"), &None, &s("m-1")).expect("ok"),
            (s("w1"), s("hi"))
        );
        assert!(send_operands(&None, &None, &None, &None).is_err());
    }
}
