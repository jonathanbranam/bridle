//! `GET /v1/wake`: the daemon decides when a principal should wake. Every reason lives in
//! [`wake_reasons`] so a new one (schedule, ticket comment) is added there, not in a prompt.
//! Ticket changes are not a reason of their own: each is a `task_update` message to the task's
//! watchers, so the unread message is the doorbell. The orchestrator's own `wait-for-wake` is separate (wake.rs).

use std::time::Duration;

use bridle_api::types::{PrincipalWakeReason, event_kind};
use tokio::time::Instant;

use crate::events::Emitter;
use crate::store::{ListMessages, Store, StoreError};
use crate::wake::Waiters;

/// How often to look again when no event arrives: covers a lagged or closed bus.
const RECHECK: Duration = Duration::from_secs(5);

/// The inboxes `target` shares (br-x6s4, docs/design/agent-addressing.md "Mentions and
/// visitors"): the local principal's first, then those of its visitors that listen on `project`
/// (no recorded home, or this project). Just `target` when it shares with nobody: an agent, a
/// visitor whose home is elsewhere, the orchestrator, whose mail follows its waiter instead, or
/// the human, who reads rather than waits and whose visitors keep their own inbox (3ehu).
pub(crate) async fn shared_inbox(
    store: &Store,
    project: &str,
    target: &str,
) -> Result<Vec<String>, StoreError> {
    let alone = vec![target.to_string()];
    let local = target.split_once('@').map_or(target, |(local, _)| local);
    let (owner, named) = match local.split_once('/') {
        Some((owner, name)) => (owner, format!("/{name}")),
        None => (local, String::new()),
    };
    if owner == crate::wake::ORCHESTRATOR || !owner.starts_with("external:") {
        return Ok(alone);
    }
    let mut inbox = vec![local.to_string()];
    for machine in store.visitor_machines(owner, project).await? {
        inbox.push(format!("{owner}{named}@{machine}"));
    }
    Ok(if inbox.iter().any(|a| a == target) {
        inbox
    } else {
        alone
    })
}

/// Whether `target` is a visitor that must leave its shared inbox to the local session, which is
/// waiting.
pub(crate) fn yields_to_local(waiters: &Waiters, inbox: &[String], target: &str) -> bool {
    inbox.first().is_some_and(|local| {
        local != target && inbox.iter().any(|a| a == target) && waiters.is_waiting(local)
    })
}

/// Why `principal` (a resolved message address) should wake now; empty means it shouldn't.
/// With `take` (a caller that isn't the human) the unread messages are returned in full but
/// stay unread: the caller's next wake or inbox acknowledges them (9aj2), so a waiter whose
/// output is lost loses nothing.
pub async fn wake_reasons(
    store: &Store,
    waiters: &Waiters,
    project: &str,
    principal: &str,
    take: bool,
) -> Result<Vec<PrincipalWakeReason>, StoreError> {
    let mut reasons = Vec::new();
    let inbox = shared_inbox(store, project, principal).await?;
    if yields_to_local(waiters, &inbox, principal) {
        return Ok(reasons);
    }
    let mut unread = Vec::new();
    for to in &inbox {
        let query = ListMessages {
            to: Some(to.clone()),
            unread: true,
            ..Default::default()
        };
        unread.extend(store.list_messages(query).await?);
    }
    // What the other side of a shared inbox was handed is its to acknowledge. Read after the
    // check above: a hand-over is recorded before that wait closes.
    let theirs = waiters.handed_to_others(&inbox, principal);
    unread.retain(|m| !theirs.contains(&m.id));
    unread.sort_by_key(|m| m.created_at);
    if !unread.is_empty() {
        reasons.push(PrincipalWakeReason {
            reason: "message".to_string(),
            message_ids: unread.iter().map(|m| m.id.clone()).collect(),
            messages: if take { unread } else { Vec::new() },
            ..Default::default()
        });
    }
    Ok(reasons)
}

/// Holds until [`wake_reasons`] is non-empty or `timeout` passes (then empty).
pub async fn wait(
    store: &Store,
    waiters: &Waiters,
    emitter: &Emitter,
    project: &str,
    principal: &str,
    timeout: Duration,
    take: bool,
) -> Result<Vec<PrincipalWakeReason>, StoreError> {
    let deadline = Instant::now() + timeout;
    // Subscribe before the first look so a message sent in between isn't missed.
    let mut events = emitter.subscribe();
    loop {
        let reasons = wake_reasons(store, waiters, project, principal, take).await?;
        if !reasons.is_empty() || Instant::now() >= deadline {
            return Ok(reasons);
        }
        let until = deadline.min(Instant::now() + RECHECK);
        let _ = tokio::time::timeout_at(until, async {
            loop {
                match events.recv().await {
                    Ok(ev) if ev.kind == event_kind::MESSAGE_SENT => break,
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    // No sender left: fall back to the timed recheck.
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        std::future::pending::<()>().await
                    }
                }
            }
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use bridle_api::types::{MessageKind, MessageState, When};

    use super::*;
    use crate::store::{NewMessage, RecipientKind};

    #[tokio::test]
    async fn a_task_update_survives_a_reopen_and_is_offered_until_read() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("bridle.db");
        let me = "external:advisor";
        let waiters = Waiters::new();
        let store = Store::open(&path).await.expect("open store");
        store
            .insert_message(NewMessage {
                from: "human".into(),
                to: me.into(),
                to_kind: RecipientKind::External,
                kind: MessageKind::TaskUpdate,
                body: "t-1 (x): comment by human: hi".into(),
                reply_to: None,
                from_project: None,
                when: When::Now,
                state: MessageState::Written,
            })
            .await
            .expect("message");
        drop(store);
        let store = Store::open(&path).await.expect("reopen");
        let got = wake_reasons(&store, &waiters, "p", me, true)
            .await
            .expect("reasons");
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].reason, "message");
        assert_eq!(got[0].messages[0].kind, MessageKind::TaskUpdate);
        // Handing over doesn't read: the same message is offered until it is acknowledged.
        let again = wake_reasons(&store, &waiters, "p", me, true)
            .await
            .expect("again");
        assert_eq!(again[0].message_ids, got[0].message_ids);
        store
            .set_message_state(
                &got[0].messages[0].id,
                MessageState::Read,
                chrono::Utc::now(),
            )
            .await
            .expect("read");
        assert!(
            wake_reasons(&store, &waiters, "p", me, true)
                .await
                .expect("acked")
                .is_empty()
        );
    }
}
