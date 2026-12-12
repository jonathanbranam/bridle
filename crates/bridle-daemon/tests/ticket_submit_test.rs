//! `POST /v1/tickets/submit`: any principal, visitors included, files an open task for the PM
//! to triage (ticket 93xm).

mod support;

use bridle_api::Client;
use bridle_api::types::{
    AgentState, DropTicketRequest, MessageQuery, NewTicketRequest, SpawnRequest,
    SubmitTicketRequest, TicketKind, TicketState, TokenCreateRequest, Workdir,
};
use support::{start_daemon_with_config, wait_for_state};

const CONFIG: &str =
    "[roles.manager]\nautostart = false\n[roles.project-manager]\nmodel = \"sonnet\"\n";

async fn visitor(daemon: &support::TestDaemon) -> Client {
    let created = daemon
        .client
        .create_token(&TokenCreateRequest {
            name: "advisor".to_string(),
            machine: Some("nuc".to_string()),
            home: None,
        })
        .await
        .expect("visitor token");
    Client::new(daemon.running.url.clone(), Some(created.token))
}

fn req() -> SubmitTicketRequest {
    SubmitTicketRequest {
        watcher: None,
        title: "idea".to_string(),
        kind: TicketKind::Feature,
        body: "details".to_string(),
    }
}

async fn inbox(client: &Client, to: &str) -> Vec<String> {
    client
        .list_messages(&MessageQuery {
            to: Some(to.to_string()),
            from: Some("system".to_string()),
            unread: false,
            limit: None,
            ..Default::default()
        })
        .await
        .expect("messages")
        .into_iter()
        .map(|m| m.body)
        .collect()
}

#[tokio::test]
async fn a_visitor_submits_a_pending_task_and_cannot_ready_plan_or_claim_it() {
    let (daemon, _tmp) = start_daemon_with_config(None, Some(CONFIG)).await;
    let pm = daemon
        .client
        .spawn(&SpawnRequest {
            ticket: None,
            components: Vec::new(),
            role: "project-manager".to_string(),
            name: Some("pm".to_string()),
            prompt: None,
            workdir: Some(Workdir::Repo),
            model: None,
            extra_allowed_tools: Vec::new(),
            extra_env: Vec::new(),
            ignore_budget: false,
        })
        .await
        .expect("spawn");
    wait_for_state(&daemon.client, &pm.id, AgentState::Idle).await;
    let v = visitor(&daemon).await;
    let task = v.submit_task(&req()).await.expect("submit");
    assert_eq!(task.state, TicketState::Pending);
    assert!(task.body.starts_with("submitted by external:advisor@nuc\n"));
    assert!(
        task.thread[0]
            .body
            .contains("submitted by external:advisor@nuc")
    );

    assert!(v.ready_task(&task.id).await.is_err());
    assert!(v.plan_task(&task.id).await.is_err());
    assert!(v.claim_task(&task.id).await.is_err());
    // It may comment on its own submission, but not on another task.
    let other = daemon
        .client
        .submit_task(&req())
        .await
        .expect("human submit");
    assert!(v.note_task(&task.id, "more").await.is_ok());
    assert!(v.note_task(&other.id, "more").await.is_err());

    let msgs = inbox(&daemon.client, &pm.id).await;
    assert!(
        msgs.iter()
            .any(|b| b.contains(&task.id) && b.contains("external:advisor@nuc")),
        "got {msgs:?}"
    );
}

#[tokio::test]
async fn dropping_a_submission_tells_the_submitter_why() {
    let (daemon, _tmp) = start_daemon_with_config(None, Some(CONFIG)).await;
    let v = visitor(&daemon).await;
    let task = v.submit_task(&req()).await.expect("submit");
    assert!(
        v.drop_task(
            &task.id,
            &DropTicketRequest {
                reason: "mine".to_string()
            }
        )
        .await
        .is_err()
    );
    daemon
        .client
        .drop_task(
            &task.id,
            &DropTicketRequest {
                reason: "duplicate of abcd".to_string(),
            },
        )
        .await
        .expect("drop");
    let msgs = inbox(&v, "external:advisor@nuc").await;
    assert!(
        msgs.iter().any(|b| b.contains("duplicate of abcd")),
        "got {msgs:?}"
    );
}

#[tokio::test]
async fn a_watcher_takes_the_creators_place_on_new_and_submit() {
    let (daemon, _tmp) = start_daemon_with_config(None, Some(CONFIG)).await;
    visitor(&daemon).await;
    let new_req = |watcher: Option<&str>| NewTicketRequest {
        watcher: watcher.map(str::to_string),
        title: "idea".to_string(),
        kind: TicketKind::Feature,
        body: String::new(),
        size: None,
        components: Vec::new(),
        for_human: false,
        priority: None,
        ticket: None,
        parent: None,
    };
    let c = &daemon.client;

    let plain = c.new_task(&new_req(None)).await.expect("new");
    assert_eq!(plain.watchers, ["human"]);
    let task = c
        .new_task(&new_req(Some("external:advisor@nuc")))
        .await
        .expect("new with watcher");
    assert_eq!(task.watchers, ["external:advisor@nuc"]);

    let plain = c.submit_task(&req()).await.expect("submit");
    assert_eq!(plain.watchers, ["human"]);
    let task = c
        .submit_task(&SubmitTicketRequest {
            watcher: Some("external:advisor@nuc".to_string()),
            ..req()
        })
        .await
        .expect("submit with watcher");
    assert_eq!(task.watchers, ["external:advisor@nuc"]);

    assert!(c.new_task(&new_req(Some("nobody"))).await.is_err());
}
