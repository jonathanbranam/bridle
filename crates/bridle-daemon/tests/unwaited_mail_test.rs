//! br-sz22, br-446k: a message to an aide, advisor or orchestrator with no waiter open says so to
//! its sender, who is told once more if it stays unread.

mod support;

use std::time::Duration;

use bridle_api::Client;
use bridle_api::discovery::store_credential;
use bridle_api::types::{
    Message, MessageKind, MessageQuery, NewTicketRequest, OutboxSendRequest,
    PeerTokenCreateRequest, PrincipalWakeQuery, SendRequest, StopWakeRequest, TicketKind,
    TokenCreateRequest, WakeStatusQuery, When,
};
use bridle_daemon::Overrides;
use support::{TestDaemon, machine_home_dir, start_daemon_named, wait_for};

const NO_MANAGER: &str = "[roles.manager]\nautostart = false\n";
/// Short enough to wait out, long enough to read or open a waiter first.
const AFTER: Duration = Duration::from_secs(3);

fn overrides() -> Overrides {
    Overrides {
        unread_note_after: AFTER,
        ..support::default_overrides()
    }
}

async fn send(client: &Client, to: &str, body: &str) -> Message {
    client
        .send(&SendRequest {
            to: Some(to.to_string()),
            body: body.to_string(),
            kind: MessageKind::Note,
            when: When::Now,
            reply_to: None,
            task: None,
        })
        .await
        .expect("send")
        .remove(0)
}

/// The `system` notes waiting for `to`.
async fn notes(daemon: &TestDaemon, to: &str) -> Vec<String> {
    daemon
        .client
        .list_messages(&MessageQuery {
            to: Some(to.to_string()),
            ..Default::default()
        })
        .await
        .expect("messages")
        .into_iter()
        .filter(|m| m.from.starts_with("system"))
        .map(|m| m.body)
        .collect()
}

fn wait_query(who: &str, session: &str) -> PrincipalWakeQuery {
    PrincipalWakeQuery {
        principal: who.to_string(),
        timeout_secs: Some(60),
        session: Some(session.to_string()),
        pid: None,
    }
}

async fn status(client: &Client, who: &str, session: Option<&str>) -> (bool, bool) {
    let s = client
        .wake_status(&WakeStatusQuery {
            principal: who.to_string(),
            session: session.map(str::to_string),
        })
        .await
        .expect("status");
    (s.waiting, s.stopped)
}

fn open_wait(client: &Client, who: &str, session: &str) {
    let (client, query) = (client.clone(), wait_query(who, session));
    tokio::spawn(async move { client.principal_wake(&query).await });
}

async fn until_waiting(client: &Client, who: &str, session: Option<&str>) {
    wait_for("an open wait", || async {
        status(client, who, session).await.0.then_some(())
    })
    .await;
}

#[tokio::test]
async fn the_send_says_so_and_the_sender_is_told_once_of_the_unread_one_only() {
    let (daemon, _tmp) =
        start_daemon_named(Some("alpha"), Some(overrides()), Some(NO_MANAGER)).await;
    let aide = daemon.external_client("aide").await;
    let sender = daemon.external_client("advisor").await;

    let read = send(&sender, "external:aide", "read me").await;
    let note = read.recipient_note.expect("no waiter note");
    assert!(note.contains("no waiter open for aide@alpha"), "{note}");
    aide.list_messages(&MessageQuery {
        to: Some("me".to_string()),
        mark_read: true,
        ..Default::default()
    })
    .await
    .expect("aide reads");
    let unread = send(&sender, "external:aide", "nobody reads this").await;

    let got = wait_for("the unread note", || async {
        let got = notes(&daemon, "external:advisor").await;
        (!got.is_empty()).then_some(got)
    })
    .await;
    // Another round of the check must not repeat it.
    tokio::time::sleep(AFTER + Duration::from_secs(1)).await;
    assert_eq!(notes(&daemon, "external:advisor").await, got);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains(&unread.id) && !got[0].contains(&read.id),
        "{got:?}"
    );
}

#[tokio::test]
async fn an_open_waiter_means_no_note_in_the_send_or_later() {
    let (daemon, _tmp) =
        start_daemon_named(Some("alpha"), Some(overrides()), Some(NO_MANAGER)).await;
    let aide = daemon.external_client("aide").await;
    let orch = daemon.external_client("orchestrator").await;
    let sender = daemon.external_client("advisor").await;

    open_wait(&aide, "external:aide", "1");
    until_waiting(&aide, "external:aide", Some("1")).await;
    let msg = send(&sender, "external:aide", "hello").await;
    assert_eq!(msg.recipient_note, None);

    // Sent with no waiter, but one is open when the note would be due. The orchestrator's
    // waiter takes messages only on its own tick, so this one is still unread then or was read.
    let msg = send(&sender, "external:orchestrator", "later").await;
    assert!(msg.recipient_note.is_some());
    open_wait(&orch, "external:orchestrator", "2");
    tokio::time::sleep(AFTER + Duration::from_secs(1)).await;
    assert!(notes(&daemon, "external:advisor").await.is_empty());
}

/// br-446k: one note per sender for one stall, however many messages they sent.
#[tokio::test]
async fn a_deaf_orchestrator_is_noted_once_to_its_sender() {
    let (daemon, _tmp) =
        start_daemon_named(Some("alpha"), Some(overrides()), Some(NO_MANAGER)).await;
    let _orch = daemon.external_client("orchestrator").await;
    let sender = daemon.external_client("advisor").await;

    let first = send(&sender, "external:orchestrator", "one").await;
    assert!(first.recipient_note.is_some());
    wait_for("the first note", || async {
        (notes(&daemon, "external:advisor").await.len() == 1).then_some(())
    })
    .await;
    let second = send(&sender, "external:orchestrator", "two").await;
    assert!(second.recipient_note.is_some());
    tokio::time::sleep(AFTER + Duration::from_secs(2)).await;
    assert_eq!(notes(&daemon, "external:advisor").await.len(), 1);
}

#[tokio::test]
async fn wake_status_tells_no_wait_from_an_open_one_and_a_stopped_one() {
    let (daemon, _tmp) =
        start_daemon_named(Some("alpha"), Some(overrides()), Some(NO_MANAGER)).await;
    let advisor = daemon.external_client("advisor").await;
    let who = "external:advisor";

    assert_eq!(status(&advisor, who, Some("1")).await, (false, false));
    open_wait(&advisor, who, "1");
    until_waiting(&advisor, who, Some("1")).await;
    // Another session of the same identity has none of its own.
    assert!(!status(&advisor, who, Some("2")).await.0);

    let stop = StopWakeRequest {
        principal: None,
        session: Some("1".to_string()),
    };
    advisor.stop_wake(&stop).await.expect("stop");
    assert_eq!(status(&advisor, who, Some("1")).await, (false, true));
    // Stopping with nothing open is on purpose too.
    let idle = StopWakeRequest {
        principal: None,
        session: Some("3".to_string()),
    };
    advisor.stop_wake(&idle).await.expect("stop");
    assert!(status(&advisor, who, Some("3")).await.1);

    // `session stop` run by the orchestrator may ask about another session's waiter.
    let orchestrator = daemon.external_client("orchestrator").await;
    assert!(!status(&orchestrator, who, None).await.0);
}

#[tokio::test]
async fn a_send_to_another_daemon_hears_of_the_missing_waiter_there() {
    let (a, tmp_a) = start_daemon_named(Some("alpha"), None, Some(NO_MANAGER)).await;
    let (b, tmp_b) = start_daemon_named(Some("beta"), Some(overrides()), Some(NO_MANAGER)).await;
    // Each can forward to the other: A is machine m1, B machine m2.
    for (from_tmp, to, me, other) in [(&tmp_a, &b, "m1", "m2"), (&tmp_b, &a, "m2", "m1")] {
        let project = &to.running.info.project;
        let token = to
            .client
            .create_peer_token(&PeerTokenCreateRequest {
                machine: me.to_string(),
                replace: false,
            })
            .await
            .expect("peer token")
            .token;
        let home = machine_home_dir(from_tmp.path());
        std::fs::create_dir_all(&home).expect("home");
        let port = to.running.url.rsplit(':').next().expect("port");
        std::fs::write(
            home.join("config.toml"),
            format!(
                "[machine]\nname = \"{me}\"\n[machines]\nm1 = \"127.0.0.1\"\nm2 = \"127.0.0.1\"\n\
                 [projects]\n{project} = {{ machine = \"{other}\", port = {port} }}\n"
            ),
        )
        .expect("config");
        store_credential(&home.join("credentials.toml"), "peer", project, &token)
            .expect("credentials");
    }
    b.external_client("aide").await;
    let sender = a.external_client("advisor").await;

    let queued = sender
        .send_outbox(&OutboxSendRequest {
            project: b.running.info.project.clone(),
            to: "external:aide".to_string(),
            body: "go".to_string(),
            kind: MessageKind::Note,
            when: When::Now,
            reply_to: None,
        })
        .await
        .expect("send");
    assert_eq!(queued.no_waiter, ["external:aide"], "{queued:?}");

    let got = wait_for("the unread note back on the sender's daemon", || async {
        let got = notes(&a, "external:advisor").await;
        (!got.is_empty()).then_some(got)
    })
    .await;
    assert!(got[0].contains(&queued.id), "{got:?}");
}

/// Two daemons, `alpha` on m1 and `beta` on m2, each able to forward to the other.
async fn two_daemons() -> (TestDaemon, TestDaemon, tempfile::TempDir, tempfile::TempDir) {
    let (a, tmp_a) = start_daemon_named(Some("alpha"), None, Some(NO_MANAGER)).await;
    let (b, tmp_b) = start_daemon_named(Some("beta"), Some(overrides()), Some(NO_MANAGER)).await;
    for (from_tmp, to, me, other) in [(&tmp_a, &b, "m1", "m2"), (&tmp_b, &a, "m2", "m1")] {
        let project = &to.running.info.project;
        let token = to
            .client
            .create_peer_token(&PeerTokenCreateRequest {
                machine: me.to_string(),
                replace: false,
            })
            .await
            .expect("peer token")
            .token;
        let home = machine_home_dir(from_tmp.path());
        std::fs::create_dir_all(&home).expect("home");
        let port = to.running.url.rsplit(':').next().expect("port");
        std::fs::write(
            home.join("config.toml"),
            format!(
                "[machine]\nname = \"{me}\"\n[machines]\nm1 = \"127.0.0.1\"\nm2 = \"127.0.0.1\"\n\
                 [projects]\n{project} = {{ machine = \"{other}\", port = {port} }}\n"
            ),
        )
        .expect("config");
        store_credential(&home.join("credentials.toml"), "peer", project, &token)
            .expect("credentials");
    }
    (a, b, tmp_a, tmp_b)
}

/// br-xgrr: a session of alpha working on beta's daemon is recorded as a watcher on alpha, told
/// there, and so is the unread note about its mail; nothing says it isn't listening.
#[tokio::test]
async fn a_watcher_and_sender_from_another_project_are_told_there() {
    let (a, b, _tmp_a, _tmp_b) = two_daemons().await;
    a.external_client("advisor").await;
    b.external_client("aide").await;
    let token = b
        .client
        .create_token(&TokenCreateRequest {
            name: "advisor".to_string(),
            machine: None,
            home: None,
        })
        .await
        .expect("token")
        .token;
    // What the advisor `finale`, launched in alpha, sends to beta's daemon.
    let post = |path: String, body: serde_json::Value| {
        let request = reqwest::Client::new()
            .post(format!("{}{path}", b.running.url))
            .bearer_auth(&token)
            .header(bridle_api::client::PROJECT_HEADER, "alpha")
            .header(bridle_api::client::ADVISOR_HEADER, "finale")
            .json(&body);
        async move {
            let response = request.send().await.expect("request");
            assert!(response.status().is_success(), "{}", response.status());
        }
    };
    let task = b
        .client
        .new_task(&NewTicketRequest {
            watcher: None,
            ticket: None,
            parent: None,
            for_human: false,
            priority: None,
            components: Vec::new(),
            title: "watched from alpha".to_string(),
            kind: TicketKind::Feature,
            body: "b".to_string(),
            size: None,
        })
        .await
        .expect("task");

    post(
        format!("/v1/tickets/{}/watch", task.id),
        serde_json::json!({}),
    )
    .await;
    let watched = b.client.get_task(&task.id).await.expect("task");
    let listed = "remote:external:advisor/finale@alpha".to_string();
    assert!(watched.watchers.contains(&listed), "{watched:?}");
    let entry = watched.thread.last().expect("entry");
    assert_eq!(entry.from_project.as_deref(), Some("alpha"));

    b.client.note_task(&task.id, "news").await.expect("note");
    let got = wait_for("the update on alpha", || async {
        let got = a
            .client
            .list_messages(&MessageQuery {
                to: Some("external:advisor/finale".to_string()),
                ..Default::default()
            })
            .await
            .expect("messages");
        (!got.is_empty()).then_some(got)
    })
    .await;
    assert!(got[0].body.contains("news"), "{got:?}");

    // Its mail to beta's aide, which has no waiter: the note goes to alpha, not beta.
    post(
        "/v1/messages".to_string(),
        serde_json::json!({"to": "external:aide", "body": "hi", "kind": "note", "when": "now"}),
    )
    .await;
    let note = wait_for("the unread note on alpha", || async {
        notes(&a, "external:advisor/finale").await.pop()
    })
    .await;
    assert!(note.contains("no aide is listening on beta"), "{note}");
    assert!(note.contains("@beta unread"), "{note}");
    assert!(notes(&b, "external:advisor/finale").await.is_empty());
}
