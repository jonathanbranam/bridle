//! `bridle agent renew`: stop the named agent, start its replacement fresh in the
//! same worktree/branch/role/model (docs/design/agent-host/agents.md,
//! Renewing).

mod support;

use bridle_api::types::{
    AgentState, EventQuery, MessageKind, MessageQuery, RemoveQuery, RenewRequest, SendRequest,
    SpawnRequest, StopRequest, Workdir, event_kind,
};
use bridle_daemon::Overrides;
use support::{
    default_overrides, fake_claude_argv_and_env_dump_wrapper, fake_claude_sessions_wrapper,
    start_daemon, wait_for_event, wait_for_state,
};

#[tokio::test]
async fn renew_replaces_the_process_in_the_same_worktree_and_branch() {
    let (daemon, _tmp) = start_daemon(None).await;

    let agent = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: None,
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    let before = wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    let old_pid = before.pid.expect("pid while idle");
    let old_session = before.session_id.clone();
    let worktree = before.worktree.clone().expect("worktree path");
    let branch = before.branch.clone().expect("branch");

    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;

    let renewed = daemon
        .client
        .renew(
            &agent.id,
            &RenewRequest {
                ignore_budget: false,
            },
        )
        .await
        .expect("renew");

    // Same identity: nothing else addressing this agent needs to know it
    // was renewed.
    assert_eq!(renewed.id, agent.id, "renew keeps the same agent id");
    assert_eq!(renewed.name, agent.name, "renew keeps the same agent name");
    // Same worktree/branch: no new worktree created, no BranchExists error.
    assert_eq!(
        renewed.worktree.as_deref(),
        Some(worktree.as_str()),
        "renew reuses the existing worktree path"
    );
    assert_eq!(
        renewed.branch.as_deref(),
        Some(branch.as_str()),
        "renew reuses the existing branch"
    );
    // Fresh session, unlike `resume` which keeps the old one.
    assert_ne!(
        renewed.session_id, old_session,
        "renew starts a brand-new session, not --resume of the old one"
    );

    let after = wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    let new_pid = after.pid.expect("pid while idle after renew");
    assert_ne!(new_pid, old_pid, "renew starts a brand-new process");

    // Only one git worktree is registered for the branch: renew attached a
    // fresh process to the one that was already there, distinct from a
    // plain spawn (which would create a second worktree on a fresh branch,
    // or fail with BranchExists reusing this one).
    let list = tokio::process::Command::new("git")
        .arg("-C")
        .arg(&daemon.repo)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .await
        .expect("git worktree list");
    let out = String::from_utf8_lossy(&list.stdout);
    let count = out
        .matches(&format!("branch refs/heads/{branch}\n"))
        .count();
    assert_eq!(
        count, 1,
        "renew must not create a second worktree for the branch"
    );

    daemon.running.shutdown();
    daemon.running.join().await.expect("join");
}

/// br-ab66: a renewed agent must get a first message of its own, even with
/// no pending messages queued for it (the common case: the agent renewed
/// itself mid-task, nothing new was sent to it) — otherwise the fresh
/// process just sits on stdin forever, since (unlike `spawn`) `renew` has no
/// `req.prompt`/`start_prompt` to send.
#[tokio::test]
async fn renew_sends_a_continuation_note_with_no_pending_messages() {
    let (daemon, _tmp) = start_daemon(None).await;

    let agent = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: None,
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;

    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;

    // No pending messages queued for the agent before this renew: the note
    // below has to come from `renew` itself.
    let renewed = daemon
        .client
        .renew(
            &agent.id,
            &RenewRequest {
                ignore_budget: false,
            },
        )
        .await
        .expect("renew");

    wait_for_event(
        &daemon.client,
        event_kind::TURN_STARTED,
        Some(&renewed.id),
        |_| true,
    )
    .await;

    let inbox = daemon
        .client
        .list_messages(&MessageQuery {
            to: Some(renewed.id.clone()),
            ..Default::default()
        })
        .await
        .expect("list messages");
    assert!(
        inbox
            .iter()
            .any(|m| m.body.contains("No handover note was written")),
        "expected a continuation note in the renewed agent's inbox, got {inbox:?}"
    );

    wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;

    daemon.running.shutdown();
    daemon.running.join().await.expect("join");
}

/// A spawn's `--allow-tool`/`--env` overrides (k8dw/2ty9) are persisted on
/// the agent, not just applied to the first process: a `renew` must reapply
/// them too, or a worker silently loses them the moment it hits its
/// `wind_down_at` threshold mid-task.
#[tokio::test]
async fn renew_reapplies_the_spawn_s_extra_allowed_tools_and_env() {
    let dump_dir = tempfile::tempdir().expect("dump tempdir");
    let argv_path = dump_dir.path().join("argv.json");
    let env_path = dump_dir.path().join("env.json");
    let wrapper = fake_claude_argv_and_env_dump_wrapper(dump_dir.path(), &argv_path, &env_path);
    let overrides = Overrides {
        claude_program: wrapper.to_string_lossy().into_owned(),
        ..default_overrides()
    };

    let (daemon, _tmp) = support::start_daemon(Some(overrides)).await;

    let agent = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: None,
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: vec!["Glob".to_string()],
            extra_env: vec![("PIXELLAB_TOKEN".to_string(), "secret-1".to_string())],
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    let before = wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    let old_pid = before.pid.expect("pid while idle");

    // The governor also spawns its own short-lived `claude` invocations
    // through the same overridden `claude_program` (usage/rate-limit
    // checks, governor.rs), which dump to these same files too. Filter on
    // `--name w1` (only the agent's own process gets `cmd.name`) so a
    // governor poll racing the read can't be mistaken for it.
    async fn check_dump(argv_path: &std::path::Path, env_path: &std::path::Path) {
        let argv: Vec<String> = support::wait_for_dump(
            "fake-claude argv dump for w1",
            argv_path,
            |argv: &Vec<String>| argv.windows(2).any(|w| w[0] == "--name" && w[1] == "w1"),
        )
        .await;
        let flag_idx = argv
            .iter()
            .position(|a| a == "--allowedTools")
            .unwrap_or_else(|| panic!("--allowedTools flag present, got {argv:?}"));
        assert!(
            argv[flag_idx + 1..].iter().any(|a| a == "Glob"),
            "expected Glob among allowed tools, got {argv:?}"
        );
        let env: std::collections::HashMap<String, String> = support::wait_for_dump(
            "fake-claude env dump for w1",
            env_path,
            |env: &std::collections::HashMap<String, String>| {
                env.get("BRIDLE_AGENT_NAME").map(String::as_str) == Some("w1")
            },
        )
        .await;
        assert_eq!(
            env.get("PIXELLAB_TOKEN").map(String::as_str),
            Some("secret-1"),
            "expected PIXELLAB_TOKEN in the child's env, got {env:?}"
        );
    }
    check_dump(&argv_path, &env_path).await;

    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;

    // The dump files already hold the original spawn's argv/env; remove them
    // so the next `check_dump` below can't pass on stale content and must
    // observe a fresh write from the renewed process.
    support::clear_dump(&argv_path);
    support::clear_dump(&env_path);

    daemon
        .client
        .renew(
            &agent.id,
            &RenewRequest {
                ignore_budget: false,
            },
        )
        .await
        .expect("renew");

    let after = wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    let new_pid = after.pid.expect("pid while idle after renew");
    assert_ne!(new_pid, old_pid, "renew starts a brand-new process");

    // Same dump paths, freshly written by the renewed process at its own
    // startup (before any turn): this now reflects the renewed invocation,
    // not the original spawn.
    check_dump(&argv_path, &env_path).await;

    daemon.running.shutdown();
    daemon.running.join().await.expect("join");
}

/// p4ks: a renew persists its fresh session id before claude has written that
/// session, so a restart in that gap left `resume` running `--resume` on a
/// session that doesn't exist (dies on the first turn). Such an agent must
/// resume into a fresh session instead.
#[tokio::test]
async fn resume_of_a_session_that_never_started_uses_a_fresh_session() {
    let dump_dir = tempfile::tempdir().expect("dump tempdir");
    let argv_path = dump_dir.path().join("argv.json");
    let wrapper = support::fake_claude_argv_dump_wrapper(dump_dir.path(), &argv_path);
    let overrides = Overrides {
        claude_program: wrapper.to_string_lossy().into_owned(),
        ..default_overrides()
    };
    let (daemon, _tmp) = start_daemon(Some(overrides)).await;

    let agent = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: None,
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;

    // The state a renew leaves behind when the daemon dies before the new
    // session's first turn.
    let stale = uuid::Uuid::new_v4().to_string();
    let conn =
        rusqlite::Connection::open(daemon.workspace.join(".bridle/bridle.db")).expect("open db");
    conn.execute(
        "UPDATE agents SET session_id = ?1, session_started = 0 WHERE id = ?2",
        rusqlite::params![stale, agent.id],
    )
    .expect("stage stale session");
    drop(conn);
    support::clear_dump(&argv_path);

    let resumed = daemon
        .client
        .resume(&agent.id, &Default::default())
        .await
        .expect("resume");
    assert_ne!(resumed.session_id, stale, "session id replaced");

    let argv: Vec<String> = support::wait_for_dump(
        "fake-claude argv dump for resumed w1",
        &argv_path,
        |argv: &Vec<String>| argv.windows(2).any(|w| w[0] == "--name" && w[1] == "w1"),
    )
    .await;
    assert!(!argv.iter().any(|a| a == "--resume"), "got {argv:?}");
    assert!(
        argv.windows(2)
            .any(|w| w[0] == "--session-id" && w[1] == resumed.session_id),
        "got {argv:?}"
    );

    // Once its first turn has started the session exists: the next resume
    // uses `--resume` again. Idle is set when the process starts, before the
    // turn's init event, so wait on the stored fact, not on the state (uwcw).
    let db_path = daemon.workspace.join(".bridle/bridle.db");
    let started = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let conn = rusqlite::Connection::open(&db_path).expect("open db");
            let started: i64 = conn
                .query_row(
                    "SELECT session_started FROM agents WHERE id = ?1",
                    rusqlite::params![agent.id],
                    |r| r.get(0),
                )
                .expect("read session_started");
            if started == 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await;
    assert!(started.is_ok(), "session_started never became 1");
    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;
    support::clear_dump(&argv_path);
    let again = daemon
        .client
        .resume(&agent.id, &Default::default())
        .await
        .expect("resume again");
    assert_eq!(again.session_id, resumed.session_id);
    let argv: Vec<String> = support::wait_for_dump(
        "fake-claude argv dump for re-resumed w1",
        &argv_path,
        |argv: &Vec<String>| argv.windows(2).any(|w| w[0] == "--name" && w[1] == "w1"),
    )
    .await;
    assert!(
        argv.windows(2)
            .any(|w| w[0] == "--resume" && w[1] == resumed.session_id),
        "got {argv:?}"
    );
}

/// p4ks: a session claude no longer has (started, but `--resume` can't find
/// it) must not kill the agent on every resume: the daemon retries once on a
/// fresh session, and the failed exit carries claude's stderr.
#[tokio::test]
async fn resume_of_a_dead_session_falls_back_to_a_fresh_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let wrapper = fake_claude_sessions_wrapper(dir.path());
    let overrides = Overrides {
        claude_program: wrapper.to_string_lossy().into_owned(),
        ..default_overrides()
    };
    let (daemon, _tmp) = start_daemon(Some(overrides)).await;

    let agent = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: None,
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    wait_for_state(&daemon.client, &agent.id, AgentState::Idle).await;
    daemon
        .client
        .stop(&agent.id, &StopRequest { now: true })
        .await
        .expect("stop");
    wait_for_state(&daemon.client, &agent.id, AgentState::Stopped).await;

    // A started session claude has since lost.
    let stale = uuid::Uuid::new_v4().to_string();
    let conn =
        rusqlite::Connection::open(daemon.workspace.join(".bridle/bridle.db")).expect("open db");
    conn.execute(
        "UPDATE agents SET session_id = ?1, session_started = 1 WHERE id = ?2",
        rusqlite::params![stale, agent.id],
    )
    .expect("stage dead session");
    drop(conn);

    daemon
        .client
        .resume(&agent.id, &Default::default())
        .await
        .expect("resume");
    let recovered = support::wait_for_agent(&daemon.client, &agent.id, |a| {
        a.session_id != stale && a.state == AgentState::Idle
    })
    .await;
    assert_ne!(recovered.session_id, stale);

    let ev = wait_for_event(
        &daemon.client,
        event_kind::AGENT_EXITED,
        Some(&agent.id),
        |e| e.data.to_string().contains("No conversation found"),
    )
    .await;
    assert!(ev.data["stderr_tail"].is_array(), "got {ev:?}");
}

/// The cleanup of a landed branch arriving while the finished worker is being renewed (its
/// process still exiting, the replacement not yet registered) must stop the replacement before
/// deleting the worktree, not delete it under a starting `claude` (kenx).
#[tokio::test]
async fn remove_during_a_renew_waits_for_it_and_reports_no_crash() {
    let (daemon, _tmp) = start_daemon(None).await;
    let c = &daemon.client;
    let agent = c
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: Some("SLEEP 3".to_string()),
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");

    let worktree = agent.worktree.clone().expect("worktree path");

    let renew_req = RenewRequest {
        ignore_budget: false,
    };
    let remove_query = RemoveQuery {
        force: true,
        ..Default::default()
    };
    let (renewed, removed) = tokio::join!(c.renew(&agent.id, &renew_req), async {
        wait_for_event(c, event_kind::AGENT_STOP_REQUESTED, Some(&agent.id), |_| {
            true
        })
        .await;
        c.remove(&agent.id, &remove_query).await
    });
    renewed.expect("renew");
    removed.expect("rm");
    assert!(!std::path::Path::new(&worktree).exists());

    let events = c
        .events(&EventQuery {
            agent: Some(agent.id.clone()),
            limit: Some(1000),
            ..Default::default()
        })
        .await
        .expect("events");
    assert!(
        !events
            .iter()
            .any(|e| e.data["to"] == AgentState::Crashed.as_str()),
        "{events:?}"
    );
    let exits: Vec<_> = events
        .iter()
        .filter(|e| e.kind == event_kind::AGENT_EXITED)
        .map(|e| e.data["reason"].as_str().unwrap_or("").to_string())
        .collect();
    // Both processes had exited before `rm` returned, each on request: the wake ignores
    // `stdin_closed`.
    assert_eq!(exits, ["stdin_closed", "stdin_closed"]);
}

/// A worker that dies after finishing its work, with no cleanup asked, is still a crash.
#[tokio::test]
async fn a_finished_worker_that_dies_unasked_is_still_a_crash() {
    let (daemon, _tmp) = start_daemon(None).await;
    let c = &daemon.client;
    let agent = c
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "worker".to_string(),
            name: Some("w1".to_string()),
            prompt: Some("done".to_string()),
            workdir: Some(Workdir::Worktree { base: None }),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");

    wait_for_state(c, &agent.id, AgentState::Idle).await;
    c.send_to_agent(
        &agent.id,
        &SendRequest {
            to: None,
            body: "CRASH".to_string(),
            kind: MessageKind::Note,
            when: bridle_api::types::When::Now,
            reply_to: None,
            task: None,
        },
    )
    .await
    .expect("send");
    wait_for_state(c, &agent.id, AgentState::Crashed).await;
    wait_for_event(c, event_kind::AGENT_STATE, Some(&agent.id), |e| {
        e.data["to"] == AgentState::Crashed.as_str()
    })
    .await;
}
