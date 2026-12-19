//! The orchestrator's wake conditions and the `wait-for-wake` long poll
//! (docs/design/agent-host/orchestrator-supervision.md, section 5), moved here from
//! `scripts/orchestrator-watch.sh`.
//!
//! Most conditions are facts in the event log (an exit, a message, a failed CI run, a budget
//! hold), so the persisted cursor is "events up to here have been delivered": a daemon restart
//! re-derives whatever was queued and undelivered. The rest are states (usage) kept in
//! memory; each fires once per crossing. `main` moving is not a wake: it needs no decision.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use bridle_api::types::{
    AgentState, Event, EventQuery, IncidentSummary, MessageKind, WakeReason, event_kind,
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use tokio::sync::{Mutex, Notify};

use crate::store::Store;

/// The wake cursor: the seq of the last event scanned when wakes were last delivered.
const CURSOR_KEY: &str = "orchestrator_wake_cursor";
/// The forward cursor: the seq of the last event whose wakes were sent to the orchestrator's home.
/// Apart from the wake cursor, which moves only when a local waiter takes the wakes: a daemon
/// whose orchestrator is a visitor never has one, and replayed every old event to the home on
/// each restart (br-q4vb).
const FORWARD_CURSOR_KEY: &str = "orchestrator_forward_cursor";
/// The principal the orchestrator's CLI calls act as, and the recipient of its messages.
pub const ORCHESTRATOR: &str = "external:orchestrator";
const FIVE_HOUR_WAKE: f64 = 0.93;
/// `resets_at` jitters by sub-seconds between polls of one window; it counts as a new window only
/// when it moves later by more than this (windows are 5 h and 7 d).
const USAGE_NEW_WINDOW_SHIFT: chrono::Duration = chrono::Duration::hours(1);
/// A fired usage wake re-arms only once utilization falls this far below its limit (or the window
/// resets), so a reading jittering around the limit is one crossing, not one per poll.
const USAGE_REARM_MARGIN: f64 = 0.03;
const SEVEN_DAY_WAKE: f64 = 0.85;
/// A poll nothing wakes is answered empty after this long.
pub const POLL_TIMEOUT: Duration = Duration::from_secs(25 * 60);
/// The longest any wake request may ask to wait: 1 h 55 min, under Claude Code's 2-hour kill of
/// background tasks. Both wake routes clamp a caller's `timeout_secs` to it.
pub const MAX_WAKE_TIMEOUT: Duration = Duration::from_secs(6900);

/// Where the orchestrator's waiter is: the machine's daemons share `$BRIDLE_HOME`, and the one
/// that holds a `wait-for-wake` writes its project here on opening and closing it (br-dg5g).
const WAITER_FILE: &str = "orchestrator-waiter";
/// A note older than this is ignored: the longest wait plus slack for the re-wait after it.
const WAITER_NOTE_TTL_SECS: u64 = MAX_WAKE_TIMEOUT.as_secs() + 120;

/// Records that `project`'s daemon holds (or just held) the orchestrator's waiter.
pub fn note_orchestrator_waiter(home: &std::path::Path, project: &str) {
    let now = Utc::now().timestamp();
    let tmp = home.join(format!("{WAITER_FILE}.{}.tmp", std::process::id()));
    let written = std::fs::write(&tmp, format!("{project} {now}\n"))
        .and_then(|()| std::fs::rename(&tmp, home.join(WAITER_FILE)));
    if let Err(e) = written {
        tracing::warn!(error = %e, "recording the orchestrator's waiter failed");
    }
}

/// Forgets the note when it names `project`: the waiter there has gone, so routing must fall
/// back to the home rather than trust the note until its TTL (br-u974). A note naming another
/// project is that daemon's and stays.
pub fn clear_orchestrator_waiter(home: &std::path::Path, project: &str) {
    if orchestrator_waiter(home).as_deref() == Some(project) {
        let _ = std::fs::remove_file(home.join(WAITER_FILE));
    }
}

/// True when mail for the orchestrator kept on `project`'s daemon will sit unseen: no waiter is
/// noted anywhere on the machine and none is open here.
pub fn orchestrator_mail_unwatched(home: &std::path::Path, open_here: u32) -> bool {
    open_here == 0 && orchestrator_waiter(home).is_none()
}

/// The project whose daemon holds the orchestrator's waiter, if one was noted recently.
pub fn orchestrator_waiter(home: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(home.join(WAITER_FILE)).ok()?;
    let (project, at) = text.trim().split_once(' ')?;
    let age = Utc::now().timestamp() - at.parse::<i64>().ok()?;
    (0..=WAITER_NOTE_TTL_SECS as i64)
        .contains(&age)
        .then(|| project.to_string())
}

/// A wake request's wait: `requested` seconds, or `default` when absent, never over
/// [`MAX_WAKE_TIMEOUT`]. Shared by both wake routes.
pub fn clamp_timeout(requested: Option<u64>, default: Duration) -> Duration {
    requested
        .map_or(default, Duration::from_secs)
        .min(MAX_WAKE_TIMEOUT)
}

/// Who is waiting: a `wait-for-wake` request open now, or one that closed within the grace.
pub struct Waiters {
    started: DateTime<Utc>,
    state: StdMutex<WaiterState>,
    /// Why the daemon is stopping, set by the first planned path to ask; `None` means a signal.
    stop_reason: StdMutex<Option<String>>,
    /// The structured form of an upgrade stop (`reason`, `at`, `from`, `to`, `expected_back_secs`).
    stop_detail: StdMutex<Option<serde_json::Value>>,
    /// `Some(reason)` once the stop is announced: every open waiter answers with it.
    stop_tx: tokio::sync::watch::Sender<Option<String>>,
}

#[derive(Default)]
struct WaiterState {
    deaf_since: Option<DateTime<Utc>>,
    open: u32,
    /// `bridle agent wake` requests open now; not part of the orchestrator's presence check.
    principal_open: Vec<PrincipalWait>,
    /// Per target: when its last `bridle agent wake` closed by itself (timeout, hang-up) and
    /// when one was ended on purpose (`--stop`), which is not a fault. A new wait clears both.
    principal_closed: HashMap<String, (DateTime<Utc>, bool)>,
    /// Messages a `bridle agent wake` printed but whose session hasn't run a wake or inbox
    /// since: (target, message id, session). In memory only: after a restart they are simply
    /// unread, and so offered again.
    unacked: Vec<(String, String, Option<String>)>,
    next_wait_id: u64,
    /// Sessions that ran `--stop` and haven't waited since: the waiter hook stays silent.
    stopped_sessions: HashSet<String>,
    last_closed: Option<DateTime<Utc>>,
    /// When a poll last answered with wakes (not an empty timeout); in memory only.
    last_delivered: Option<DateTime<Utc>>,
}

/// One open `bridle agent wake`: who it waits as, which session started it, and the way to end it.
struct PrincipalWait {
    id: u64,
    target: String,
    session: Option<String>,
    end: tokio::sync::oneshot::Sender<()>,
}

/// Held for as long as a wake request is open; dropping it (also when the client hangs up)
/// starts the grace.
pub struct WaiterGuard(Arc<Waiters>);

impl Drop for WaiterGuard {
    fn drop(&mut self) {
        let mut st = self.0.state.lock().expect("waiters lock");
        st.open -= 1;
        st.last_closed = Some(Utc::now());
    }
}

/// Held for as long as a `bridle agent wake` request is open.
pub struct PrincipalGuard(Arc<Waiters>, u64);

impl Drop for PrincipalGuard {
    fn drop(&mut self) {
        let id = self.1;
        let mut st = self.0.state.lock().expect("waiters lock");
        // Absent when `--stop` or a newer wait already took it out: those record themselves.
        if let Some(i) = st.principal_open.iter().position(|w| w.id == id) {
            let w = st.principal_open.remove(i);
            st.principal_closed.insert(w.target, (Utc::now(), false));
        }
    }
}

impl Waiters {
    pub fn new(started: DateTime<Utc>) -> Arc<Self> {
        Arc::new(Waiters {
            started,
            state: Default::default(),
            stop_reason: Default::default(),
            stop_detail: Default::default(),
            stop_tx: tokio::sync::watch::channel(None).0,
        })
    }

    /// Registers a `bridle agent wake` for `target`. A wait from the same `session` that is
    /// still open is ended (its receiver resolves): replacement is per session, not per identity,
    /// because identities are shared; a wait with no session replaces nothing. The receiver
    /// resolves when this wait is itself ended, by a newer wait or by [`Waiters::end_principal_waits`].
    pub fn principal_opened(
        self: &Arc<Self>,
        target: &str,
        session: Option<&str>,
    ) -> (PrincipalGuard, tokio::sync::oneshot::Receiver<()>) {
        let mut st = self.state.lock().expect("waiters lock");
        if let Some(s) = session {
            let (old, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut st.principal_open)
                .into_iter()
                .partition(|w| w.session.as_deref() == Some(s));
            st.principal_open = keep;
            for w in old {
                let _ = w.end.send(());
            }
        }
        st.principal_closed.remove(target);
        if let Some(s) = session {
            st.stopped_sessions.remove(s);
        }
        st.next_wait_id += 1;
        let id = st.next_wait_id;
        let (end, rx) = tokio::sync::oneshot::channel();
        st.principal_open.push(PrincipalWait {
            id,
            target: target.to_string(),
            session: session.map(str::to_string),
            end,
        });
        (PrincipalGuard(self.clone(), id), rx)
    }

    /// Ends open `bridle agent wake` waits: those of `session` when given, else those waiting as
    /// `target`. Returns how many it ended.
    pub fn end_principal_waits(&self, target: &str, session: Option<&str>) -> usize {
        let mut st = self.state.lock().expect("waiters lock");
        let (hit, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut st.principal_open)
            .into_iter()
            .partition(|w| match session {
                Some(s) => w.session.as_deref() == Some(s),
                None => w.target == target,
            });
        st.principal_open = keep;
        let stopped = hit.iter().filter_map(|w| w.session.clone());
        st.stopped_sessions.extend(stopped);
        if let Some(s) = session {
            st.stopped_sessions.insert(s.to_string());
        }
        let n = hit.len();
        let now = Utc::now();
        let mut targets: Vec<String> = hit.iter().map(|w| w.target.clone()).collect();
        if session.is_none() {
            targets.push(target.to_string());
        }
        for t in targets {
            st.principal_closed.insert(t, (now, true));
        }
        for w in hit {
            let _ = w.end.send(());
        }
        n
    }

    /// Whether something is waiting that a message to `target` would wake.
    pub fn is_waiting(&self, target: &str) -> bool {
        let st = self.state.lock().expect("waiters lock");
        // `wait-for-wake` is the orchestrator's alone and carries no target.
        (target == ORCHESTRATOR && st.open > 0)
            || st.principal_open.iter().any(|w| w.target == target)
    }

    /// For the waiter Stop hook: whether `session` (else anyone, as `target`) has a wait open,
    /// and whether it ended one on purpose.
    pub fn wait_status(&self, target: &str, session: Option<&str>) -> (bool, bool) {
        let waiting = match session {
            Some(s) => {
                let st = self.state.lock().expect("waiters lock");
                st.principal_open
                    .iter()
                    .any(|w| w.session.as_deref() == Some(s))
            }
            None => self.is_waiting(target),
        };
        let st = self.state.lock().expect("waiters lock");
        let stopped = session.is_some_and(|s| st.stopped_sessions.contains(s))
            || st.principal_closed.get(target).is_some_and(|(_, s)| *s);
        (waiting, stopped)
    }

    /// Notes that `ids` were handed to a wait of `session` as `target` and await its next call.
    pub fn handed_over(&self, target: &str, session: Option<&str>, ids: &[String]) {
        let mut st = self.state.lock().expect("waiters lock");
        for id in ids {
            st.unacked
                .retain(|(t, i, s)| !(t == target && i == id && s.as_deref() == session));
            st.unacked
                .push((target.to_string(), id.clone(), session.map(str::to_string)));
        }
    }

    /// Takes the messages `session` was handed as `target` and hasn't acknowledged: its next
    /// wake is the acknowledgement. Other sessions' hand-overs stay, so those are offered again.
    pub fn take_unacked(&self, target: &str, session: Option<&str>) -> Vec<String> {
        let mut st = self.state.lock().expect("waiters lock");
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut st.unacked)
            .into_iter()
            .partition(|(t, _, s)| t == target && s.as_deref() == session);
        st.unacked = rest;
        mine.into_iter().map(|(_, id, _)| id).collect()
    }

    /// Forgets `ids`: they were read some other way (the inbox), nothing is left to acknowledge.
    pub fn forget_unacked(&self, ids: &[String]) {
        self.state
            .lock()
            .expect("waiters lock")
            .unacked
            .retain(|(_, i, _)| !ids.contains(i));
    }

    /// Records why the daemon is about to stop; the first caller wins.
    pub fn set_stop_reason(&self, reason: String) {
        self.stop_reason
            .lock()
            .expect("stop reason lock")
            .get_or_insert(reason);
    }

    /// Records the structured detail of the stop, for waiters that want fields not text.
    pub fn set_stop_detail(&self, detail: serde_json::Value) {
        self.stop_detail
            .lock()
            .expect("stop detail lock")
            .get_or_insert(detail);
    }

    /// The detail set by [`Self::set_stop_detail`], if the stop gave one.
    pub fn stop_detail(&self) -> Option<serde_json::Value> {
        self.stop_detail.lock().expect("stop detail lock").clone()
    }

    /// Ends every open waiter with the stop reason (`default` when no planned path gave one).
    /// Returns the reason and how many waiters were open; the count is taken before they are
    /// told, so none has left yet.
    pub fn announce_stop(&self, default: &str) -> (String, u32) {
        let reason = self
            .stop_reason
            .lock()
            .expect("stop reason lock")
            .get_or_insert_with(|| default.to_string())
            .clone();
        let st = self.state.lock().expect("waiters lock");
        let n = st.open + st.principal_open.len() as u32;
        drop(st);
        self.stop_tx.send_replace(Some(reason.clone()));
        (reason, n)
    }

    /// Resolves with the reason once the stop is announced.
    pub async fn stopping(&self) -> String {
        let mut rx = self.stop_tx.subscribe();
        // The guard `wait_for` returns isn't Send, so it is dropped before any later await.
        let reason = rx.wait_for(|v| v.is_some()).await.ok().map(|v| v.clone());
        match reason {
            Some(r) => r.unwrap_or_default(),
            None => std::future::pending().await,
        }
    }

    pub fn opened(self: &Arc<Self>) -> WaiterGuard {
        self.state.lock().expect("waiters lock").open += 1;
        WaiterGuard(self.clone())
    }

    /// Wake requests open now.
    pub fn open_count(&self) -> u32 {
        self.state.lock().expect("waiters lock").open
    }

    /// A poll answered with wakes just now.
    pub fn delivered(&self, at: DateTime<Utc>) {
        self.state.lock().expect("waiters lock").last_delivered = Some(at);
    }

    /// Whether a request is open now (the orchestrator's or any other principal's), and when
    /// wakes were last delivered. The waiter incident does not read this: it uses
    /// [`Self::absent_since`], which counts the orchestrator's requests only.
    pub fn snapshot(&self) -> (bool, Option<DateTime<Utc>>) {
        let st = self.state.lock().expect("waiters lock");
        (
            st.open > 0 || !st.principal_open.is_empty(),
            st.last_delivered,
        )
    }

    /// Like [`Self::absent_since`] for one `bridle agent wake` target (an aide or advisor
    /// session): `None` while a wait is open, after a `--stop`, or inside the grace. `floor` is
    /// the session's start.
    pub fn principal_absent_since(
        &self,
        target: &str,
        now: DateTime<Utc>,
        grace: Duration,
        floor: DateTime<Utc>,
    ) -> Option<DateTime<Utc>> {
        let st = self.state.lock().expect("waiters lock");
        if st.principal_open.iter().any(|w| w.target == target) {
            return None;
        }
        let since = match st.principal_closed.get(target) {
            // A stop from before this session started was for an earlier one.
            Some((at, true)) if *at >= floor => return None,
            Some((at, _)) => (*at).max(floor),
            None => self.started.max(floor),
        };
        (now - since > chrono::Duration::from_std(grace).unwrap_or(chrono::Duration::MAX))
            .then_some(since)
    }

    /// The orchestrator's current no-waiter alarm, set by its supervisor's tick.
    pub fn set_deaf_since(&self, since: Option<DateTime<Utc>>) {
        self.state.lock().expect("waiters lock").deaf_since = since;
    }

    /// The no-waiter alarm as `bridle status` lists it; gone as soon as a wait is open, without
    /// waiting for the supervisor's next tick.
    pub fn deaf_incident(&self) -> Option<IncidentSummary> {
        let st = self.state.lock().expect("waiters lock");
        let since = st.deaf_since.filter(|_| st.open == 0)?;
        Some(IncidentSummary {
            id: "no-waiter".to_string(),
            title: "orchestrator has no wake command running".to_string(),
            since,
        })
    }

    /// Since when nobody has been waiting, if that is longer than `grace`. `floor` is when
    /// there could first have been a waiter (the session's launch): a session that only just
    /// started hasn't had time to start its command.
    pub fn absent_since(
        &self,
        now: DateTime<Utc>,
        grace: Duration,
        floor: DateTime<Utc>,
    ) -> Option<DateTime<Utc>> {
        let st = self.state.lock().expect("waiters lock");
        if st.open > 0 {
            return None;
        }
        let since = st.last_closed.unwrap_or(self.started).max(floor);
        (now - since > chrono::Duration::from_std(grace).unwrap_or(chrono::Duration::MAX))
            .then_some(since)
    }
}

#[derive(Default)]
struct State {
    /// Events up to here have been looked at; `None` until the first tick.
    scanned: Option<i64>,
    /// Events up to here were forwarded home before this start; read once with `scanned`.
    forwarded: i64,
    pending: Vec<WakeReason>,
    /// Wakes queued since the last tick that haven't been sent home yet.
    unforwarded: Vec<WakeReason>,
    /// Windows whose usage wake has fired, with the `resets_at` of the window it fired in.
    usage_fired: HashMap<String, Option<DateTime<Utc>>>,
}

pub struct Wakes {
    store: Store,
    state: Mutex<State>,
    notify: Notify,
    /// Where wakes are forwarded as system messages when the orchestrator's home is another
    /// daemon; set once the daemon has built its outbox.
    outbox: std::sync::OnceLock<crate::outbox::Outbox>,
}

impl Wakes {
    pub fn new(store: Store) -> Arc<Self> {
        Arc::new(Wakes {
            store,
            state: Default::default(),
            notify: Notify::new(),
            outbox: Default::default(),
        })
    }

    pub fn set_outbox(&self, outbox: crate::outbox::Outbox) {
        let _ = self.outbox.set(outbox);
    }

    /// Sends a wake to every home daemon of a visiting orchestrator as a `system` message, so the
    /// single waiter there wakes for it (3haz). One outbox row per wake and home. This daemon's
    /// own waiter is still woken by the wake itself: that path stays until the message path is
    /// verified. Messages and questions are messages already, and a stop is this daemon's own.
    async fn forward_home(&self, wakes: &[WakeReason]) {
        let Some(outbox) = self.outbox.get() else {
            return;
        };
        let news: Vec<&WakeReason> = wakes
            .iter()
            .filter(|w| {
                !matches!(
                    w.reason.as_str(),
                    "message" | "question" | bridle_api::types::DAEMON_STOPPING_WAKE
                )
            })
            .collect();
        if news.is_empty() {
            return;
        }
        // A daemon with its own orchestrator keeps its wakes for it: a visiting orchestrator
        // homed elsewhere (vesta's, on dalek's daemon) supervises nothing here, and a copy
        // would reach it instead of, or besides, the one the wake is about (br-nncj).
        // The one exception is a local orchestrator whose direct token records a home (the
        // machine's own orchestrator, br-j86p): its wakes go there like a visitor's.
        let local = match self.store.external_exists("orchestrator").await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!(error = %e, "looking up the local orchestrator failed");
                return;
            }
        };
        let waiter = orchestrator_waiter(outbox.bridle_home());
        let homes = if local && waiter.as_deref() == Some(outbox.project()) {
            // The waiter is on this daemon: it hears the wakes itself.
            Ok(Vec::new())
        } else if local && let Some(w) = waiter.filter(|w| outbox.check_destination(w).is_ok()) {
            // The waiter is on another project of this machine, wherever that is (br-dg5g).
            Ok(vec![w])
        } else if local {
            self.store
                .visitor_home(ORCHESTRATOR)
                .await
                .map(|h| h.into_iter().collect())
        } else {
            self.store.visitor_homes_named("orchestrator").await
        };
        let homes: Vec<String> = match homes {
            Ok(h) => h,
            Err(e) => {
                tracing::warn!(error = %e, "looking up the orchestrator's home failed");
                return;
            }
        };
        let machine = outbox.machine_name();
        let at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        for home in homes {
            if outbox.check_destination(&home).is_err() {
                continue;
            }
            for w in &news {
                let row = crate::store::OutboxRow {
                    id: String::new(),
                    project: home.clone(),
                    from: format!("system@{machine}"),
                    to: ORCHESTRATOR.to_string(),
                    kind: MessageKind::System,
                    body: format!("[{}] {} (as of {at})", w.reason, w.text),
                    reply_to: None,
                    when: bridle_api::types::When::Now,
                    attempts: 0,
                    last_error: None,
                };
                if let Err(e) = self.store.outbox_enqueue(row).await {
                    tracing::warn!(error = %e, "queueing a wake for the orchestrator's home failed");
                }
            }
            let outbox = outbox.clone();
            tokio::spawn(async move { outbox.flush(&home).await });
        }
    }

    /// Looks for new wake conditions and queues them.
    pub async fn tick(&self, _now: DateTime<Utc>) {
        let mut st = self.state.lock().await;
        if let Err(e) = self.scan(&mut st).await {
            tracing::warn!(error = %e, "orchestrator wake scan failed; retrying next tick");
        }
        if !st.pending.is_empty() {
            self.notify.notify_one();
        }
        let fresh = std::mem::take(&mut st.unforwarded);
        let scanned = st.scanned;
        drop(st);
        self.forward_home(&fresh).await;
        if let Some(seq) = scanned
            && let Err(e) = self
                .store
                .swap_meta(FORWARD_CURSOR_KEY, &seq.to_string())
                .await
        {
            tracing::warn!(error = %e, "saving the wake forward cursor failed");
        }
    }

    async fn scan(&self, st: &mut State) -> Result<(), crate::store::StoreError> {
        let mut since = match st.scanned {
            Some(s) => s,
            None => {
                // First ever run: start at the tail rather than replaying the history.
                let cursor = match self.store.get_meta(CURSOR_KEY).await? {
                    Some(v) => v.parse().unwrap_or(0),
                    None => {
                        let tail = self.tail().await?;
                        self.store.swap_meta(CURSOR_KEY, &tail.to_string()).await?;
                        tail
                    }
                };
                st.forwarded = match self.store.get_meta(FORWARD_CURSOR_KEY).await? {
                    Some(v) => v.parse().unwrap_or(0),
                    // Upgrading: what is already past was forwarded by earlier starts.
                    None => self.tail().await?,
                };
                st.scanned = Some(cursor);
                cursor
            }
        };
        loop {
            let events = self
                .store
                .list_events(EventQuery {
                    since: Some(since),
                    agent: None,
                    kind: None,
                    limit: Some(500),
                    message: None,
                    to: None,
                })
                .await?;
            let Some(last) = events.last().map(|e| e.seq) else {
                break;
            };
            for ev in &events {
                if let Some(w) = self.wake_for_event(ev).await {
                    if ev.seq > st.forwarded {
                        st.unforwarded.push(w.clone());
                    }
                    st.pending.push(w);
                }
            }
            since = last;
            st.scanned = Some(last);
        }

        self.check_usage(st).await?;
        Ok(())
    }

    async fn tail(&self) -> Result<i64, crate::store::StoreError> {
        let recent = self
            .store
            .list_events(EventQuery {
                limit: Some(1),
                ..Default::default()
            })
            .await?;
        Ok(recent.last().map_or(0, |e| e.seq))
    }

    async fn wake_for_event(&self, ev: &Event) -> Option<WakeReason> {
        let d = &ev.data;
        let agent = ev.agent.as_deref().unwrap_or("?");
        let (reason, text) = match ev.kind.as_str() {
            event_kind::AGENT_EXITED => {
                let why = d["reason"].as_str().unwrap_or("");
                if why == "stdin_closed" || why == "budget_paused" {
                    return None;
                }
                ("agent_exited", format!("agent {agent} exited ({why})"))
            }
            event_kind::AGENT_STATE if d["to"] == AgentState::Crashed.as_str() => {
                ("agent_crashed", format!("agent {agent} crashed"))
            }
            event_kind::AGENT_STALLED => ("agent_stalled", format!("agent {agent} stalled")),
            event_kind::CI_COMPLETED if d["conclusion"] == "failure" => (
                "ci_failed",
                format!(
                    "CI failed on {}: {}{}",
                    d["sha"].as_str().unwrap_or("?"),
                    d["failures"]
                        .as_str()
                        .map(|f| format!("{f}; "))
                        .unwrap_or_default(),
                    d["url"].as_str().unwrap_or("no url")
                ),
            ),
            event_kind::BUDGET_STATE if d["to"] != "normal" => (
                "budget_hold",
                format!(
                    "budget governor: {} -> {}",
                    d["from"].as_str().unwrap_or("?"),
                    d["to"].as_str().unwrap_or("?")
                ),
            ),
            event_kind::TASK_CREATED if d["kind"] == "incident" => {
                let task_id = d["task"].as_str().unwrap_or("?");
                ("incident_created", format!("incident {task_id} created"))
            }
            event_kind::TASK_NO_MANAGER => {
                ("no_manager", d["text"].as_str().unwrap_or("?").to_string())
            }
            event_kind::MESSAGE_SENT => return self.wake_for_message(ev).await,
            _ => return None,
        };
        Some(WakeReason {
            reason: reason.to_string(),
            text,
            detail: serde_json::to_value(ev).unwrap_or(Value::Null),
        })
    }

    /// A message to the orchestrator, or a question to the human, by the event's seq: no
    /// dependence on anyone marking anything read.
    async fn wake_for_message(&self, ev: &Event) -> Option<WakeReason> {
        let to = ev.data["to"].as_str()?;
        if to != ORCHESTRATOR && to != "human" {
            return None;
        }
        let msg = self
            .store
            .get_message(ev.data["message"].as_str()?)
            .await
            .ok()??;
        let (reason, text) = if to == ORCHESTRATOR {
            ("message", format!("message {} from {}", msg.id, msg.from))
        } else if msg.kind == MessageKind::Question {
            (
                "question",
                format!("question {} to the human from {}", msg.id, msg.from),
            )
        } else {
            return None;
        };
        Some(WakeReason {
            reason: reason.to_string(),
            text,
            detail: serde_json::to_value(&msg).unwrap_or(Value::Null),
        })
    }

    async fn check_usage(&self, st: &mut State) -> Result<(), crate::store::StoreError> {
        for rl in self.store.rate_limits().await? {
            let limit = match rl.window.as_str() {
                "five_hour" => FIVE_HOUR_WAKE,
                "seven_day" => SEVEN_DAY_WAKE,
                _ => continue,
            };
            let util = rl.utilization.unwrap_or(0.0);
            if util < limit - USAGE_REARM_MARGIN {
                st.usage_fired.remove(&rl.window);
            }
            let new_window = match (st.usage_fired.get(&rl.window), rl.resets_at) {
                (Some(Some(fired_in)), Some(now)) => now - *fired_in > USAGE_NEW_WINDOW_SHIFT,
                _ => false,
            };
            if new_window {
                st.usage_fired.remove(&rl.window);
            }
            if util >= limit && !st.usage_fired.contains_key(&rl.window) {
                st.usage_fired.insert(rl.window.clone(), rl.resets_at);
                let wake = WakeReason {
                    reason: "usage".to_string(),
                    text: format!("{} usage at {:.0}%", rl.window, util * 100.0),
                    detail: serde_json::to_value(&rl).unwrap_or(Value::Null),
                };
                st.unforwarded.push(wake.clone());
                st.pending.push(wake);
            }
        }
        Ok(())
    }

    /// Queues a wake the supervisor raised (a context or uptime note); it is delivered like the
    /// rest, and never lost to a waiter that isn't there.
    pub async fn push(&self, wake: WakeReason) {
        self.forward_home(std::slice::from_ref(&wake)).await;
        self.state.lock().await.pending.push(wake);
        self.notify.notify_one();
    }

    /// Takes every queued wake and marks them delivered.
    pub async fn take(&self) -> Vec<WakeReason> {
        let mut st = self.state.lock().await;
        if st.pending.is_empty() {
            return Vec::new();
        }
        if let Some(seq) = st.scanned
            && let Err(e) = self.store.swap_meta(CURSOR_KEY, &seq.to_string()).await
        {
            tracing::warn!(error = %e, "saving the orchestrator wake cursor failed");
        }
        std::mem::take(&mut st.pending)
    }

    /// The long poll: the queued wakes, at once if there are any, else as soon as one comes up;
    /// empty after `timeout`.
    pub async fn wait(&self, timeout: Duration) -> Vec<WakeReason> {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let wakes = self.take().await;
            if !wakes.is_empty() {
                return wakes;
            }
            tokio::select! {
                _ = self.notify.notified() => {}
                _ = tokio::time::sleep_until(deadline) => return Vec::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_closed_waiter_is_forgotten_and_unwatched_mail_is_flagged() {
        let dir = tempfile::tempdir().expect("tmp");
        note_orchestrator_waiter(dir.path(), "flume");
        assert!(!orchestrator_mail_unwatched(dir.path(), 0));
        // Another project's close leaves the note alone.
        clear_orchestrator_waiter(dir.path(), "remus-home");
        assert_eq!(orchestrator_waiter(dir.path()).as_deref(), Some("flume"));
        clear_orchestrator_waiter(dir.path(), "flume");
        assert_eq!(orchestrator_waiter(dir.path()), None);
        assert!(orchestrator_mail_unwatched(dir.path(), 0));
        assert!(!orchestrator_mail_unwatched(dir.path(), 1));
    }

    #[test]
    fn the_waiter_note_names_its_project_until_it_goes_stale() {
        let dir = tempfile::tempdir().expect("tmp");
        assert_eq!(orchestrator_waiter(dir.path()), None);
        note_orchestrator_waiter(dir.path(), "bridle");
        assert_eq!(orchestrator_waiter(dir.path()).as_deref(), Some("bridle"));
        let old = Utc::now().timestamp() - WAITER_NOTE_TTL_SECS as i64 - 1;
        std::fs::write(dir.path().join(WAITER_FILE), format!("bridle {old}\n")).expect("write");
        assert_eq!(orchestrator_waiter(dir.path()), None);
    }

    use bridle_api::types::{RateLimit, When};
    use serde_json::json;

    use super::*;
    use crate::store::{NewMessage, RecipientKind};

    #[test]
    fn wake_timeouts_are_honoured_up_to_the_cap_and_clamped_above() {
        let min = |m: u64| Duration::from_secs(m * 60);
        assert_eq!(clamp_timeout(Some(90 * 60), POLL_TIMEOUT), min(90));
        assert_eq!(clamp_timeout(Some(6900), POLL_TIMEOUT), min(115));
        assert_eq!(clamp_timeout(Some(7200), POLL_TIMEOUT), min(115));
        assert_eq!(clamp_timeout(Some(u64::MAX), POLL_TIMEOUT), min(115));
        // Absent: the orchestrator's 25 minutes stay its default; an agent's default is the cap.
        assert_eq!(clamp_timeout(None, POLL_TIMEOUT), min(25));
        assert_eq!(clamp_timeout(None, MAX_WAKE_TIMEOUT), min(115));
    }

    struct Rig {
        store: Store,
        wakes: Arc<Wakes>,
        repo: tempfile::TempDir,
        _db: tempfile::TempDir,
    }

    fn git(dir: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    }

    async fn rig() -> Rig {
        let db = tempfile::tempdir().expect("tempdir");
        let store = Store::open(db.path().join("bridle.db"))
            .await
            .expect("store");
        let repo = tempfile::tempdir().expect("tempdir");
        git(repo.path(), &["init", "-q", "-b", "main"]);
        git(repo.path(), &["commit", "-q", "--allow-empty", "-m", "one"]);
        let wakes = Wakes::new(store.clone());
        // The first tick sets the cursor at the tail.
        wakes.tick(Utc::now()).await;
        Rig {
            store,
            wakes,
            repo,
            _db: db,
        }
    }

    impl Rig {
        async fn event(&self, kind: &str, agent: Option<&str>, data: Value) {
            self.store
                .append_event(kind, "system".into(), agent.map(String::from), data)
                .await
                .expect("event");
        }

        async fn message(&self, to: &str, kind: MessageKind) {
            let m = self
                .store
                .insert_message(NewMessage {
                    from: "human".into(),
                    to: to.into(),
                    to_kind: if to == "human" {
                        RecipientKind::Human
                    } else {
                        RecipientKind::External
                    },
                    kind,
                    body: "hi".into(),
                    reply_to: None,
                    when: When::Now,
                    state: bridle_api::types::MessageState::Pending,
                })
                .await
                .expect("message");
            self.event(
                event_kind::MESSAGE_SENT,
                None,
                json!({"message": m.id, "to": to}),
            )
            .await;
        }

        async fn reasons(&self, now: DateTime<Utc>) -> Vec<String> {
            self.wakes.tick(now).await;
            self.wakes
                .take()
                .await
                .into_iter()
                .map(|w| w.reason)
                .collect()
        }
    }

    #[tokio::test]
    async fn agent_conditions_fire_once() {
        let r = rig().await;
        r.event(
            event_kind::AGENT_EXITED,
            Some("a1"),
            json!({"reason": "exit"}),
        )
        .await;
        r.event(
            event_kind::AGENT_EXITED,
            Some("a2"),
            json!({"reason": "stdin_closed"}),
        )
        .await;
        r.event(
            event_kind::AGENT_STATE,
            Some("a3"),
            json!({"from": "working", "to": "crashed"}),
        )
        .await;
        r.event(
            event_kind::AGENT_STATE,
            Some("a3"),
            json!({"from": "idle", "to": "working"}),
        )
        .await;
        r.event(event_kind::AGENT_STALLED, Some("a4"), json!({}))
            .await;
        assert_eq!(
            r.reasons(Utc::now()).await,
            ["agent_exited", "agent_crashed", "agent_stalled"]
        );
        assert!(r.reasons(Utc::now()).await.is_empty());
    }

    #[tokio::test]
    async fn messages_questions_ci_and_holds() {
        let r = rig().await;
        r.message(ORCHESTRATOR, MessageKind::Note).await;
        r.message("human", MessageKind::Question).await;
        r.message("human", MessageKind::Note).await;
        r.event(
            event_kind::CI_COMPLETED,
            None,
            json!({"sha": "abc", "conclusion": "success"}),
        )
        .await;
        r.event(
            event_kind::CI_COMPLETED,
            None,
            json!({"sha": "def", "conclusion": "failure"}),
        )
        .await;
        r.event(
            event_kind::BUDGET_STATE,
            None,
            json!({"from": "normal", "to": "holding"}),
        )
        .await;
        r.event(
            event_kind::BUDGET_STATE,
            None,
            json!({"from": "holding", "to": "normal"}),
        )
        .await;
        assert_eq!(
            r.reasons(Utc::now()).await,
            ["message", "question", "ci_failed", "budget_hold"]
        );
        assert!(r.reasons(Utc::now()).await.is_empty());
    }

    #[tokio::test]
    async fn queued_wakes_survive_and_return_at_once() {
        let r = rig().await;
        r.event(event_kind::AGENT_STALLED, Some("a"), json!({}))
            .await;
        r.wakes.tick(Utc::now()).await;
        // Nobody is waiting yet; the poll that arrives later returns at once.
        let got = tokio::time::timeout(Duration::from_secs(1), r.wakes.wait(POLL_TIMEOUT))
            .await
            .expect("returned at once");
        assert_eq!(got.len(), 1);
        // And an empty poll times out empty.
        assert!(r.wakes.wait(Duration::from_millis(20)).await.is_empty());
    }

    #[tokio::test]
    async fn a_waiting_poll_is_woken_by_the_next_tick() {
        let r = rig().await;
        let w = r.wakes.clone();
        let poll = tokio::spawn(async move { w.wait(POLL_TIMEOUT).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        r.event(event_kind::AGENT_STALLED, Some("a"), json!({}))
            .await;
        r.wakes.tick(Utc::now()).await;
        let got = tokio::time::timeout(Duration::from_secs(1), poll)
            .await
            .expect("woken")
            .expect("join");
        assert_eq!(got.len(), 1);
    }

    #[tokio::test]
    async fn a_restart_does_not_forward_old_events_again() {
        let r = rig().await;
        r.event(
            event_kind::AGENT_EXITED,
            Some("a"),
            json!({"reason": "daemon_shutdown"}),
        )
        .await;
        r.wakes.tick(Utc::now()).await;
        // Never taken (no local waiter), so the wake cursor stays; the forward cursor moves.
        for _ in 0..3 {
            let again = Wakes::new(r.store.clone());
            again.tick(Utc::now()).await;
            assert!(again.state.lock().await.unforwarded.is_empty());
        }
    }

    #[tokio::test]
    async fn the_cursor_is_stored_only_on_delivery() {
        let r = rig().await;
        r.event(event_kind::AGENT_STALLED, Some("a"), json!({}))
            .await;
        r.wakes.tick(Utc::now()).await;
        // A restart before delivery re-derives the wake from the events.
        let again = Wakes::new(r.store.clone());
        again.tick(Utc::now()).await;
        assert_eq!(again.take().await.len(), 1);
        // After delivery a restart doesn't repeat it.
        let after = Wakes::new(r.store.clone());
        after.tick(Utc::now()).await;
        assert!(after.take().await.is_empty());
    }

    #[tokio::test]
    async fn usage_fires_once_per_crossing() {
        let r = rig().await;
        let set = |u: f64| RateLimit {
            window: "five_hour".into(),
            status: None,
            utilization: Some(u),
            resets_at: None,
            observed_at: Utc::now(),
        };
        r.store.upsert_rate_limit(set(0.92)).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        r.store.upsert_rate_limit(set(0.94)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
        r.store.upsert_rate_limit(set(0.96)).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        r.store.upsert_rate_limit(set(0.1)).await.expect("rl");
        r.reasons(Utc::now()).await;
        r.store.upsert_rate_limit(set(0.95)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
    }

    #[tokio::test]
    async fn usage_hovering_at_the_limit_fires_once() {
        let r = rig().await;
        let set = |u: f64| RateLimit {
            window: "seven_day".into(),
            status: None,
            utilization: Some(u),
            resets_at: None,
            observed_at: Utc::now(),
        };
        r.store.upsert_rate_limit(set(0.85)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
        for u in [0.849, 0.85, 0.849, 0.85, 0.83] {
            r.store.upsert_rate_limit(set(u)).await.expect("rl");
            assert!(r.reasons(Utc::now()).await.is_empty(), "{u}");
        }
        // Well below the limit re-arms; the next crossing fires.
        r.store.upsert_rate_limit(set(0.80)).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        r.store.upsert_rate_limit(set(0.86)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
    }

    #[tokio::test]
    async fn usage_fires_again_in_a_new_window() {
        let r = rig().await;
        let set = |u: f64, day: i64| RateLimit {
            window: "seven_day".into(),
            status: None,
            utilization: Some(u),
            resets_at: Some(Utc::now() + chrono::Duration::days(day)),
            observed_at: Utc::now(),
        };
        let first = set(0.86, 1);
        r.store.upsert_rate_limit(first.clone()).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
        r.store.upsert_rate_limit(first).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        r.store.upsert_rate_limit(set(0.86, 8)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
    }

    #[tokio::test]
    async fn a_late_reading_from_the_old_window_fires_nothing() {
        let r = rig().await;
        let set = |u: f64, day: i64| RateLimit {
            window: "seven_day".into(),
            status: None,
            utilization: Some(u),
            resets_at: Some(Utc::now() + chrono::Duration::days(day)),
            observed_at: Utc::now(),
        };
        r.store.upsert_rate_limit(set(0.0, 7)).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        r.store.upsert_rate_limit(set(0.89, -1)).await.expect("rl");
        assert!(r.reasons(Utc::now()).await.is_empty());
        let kept = r.store.rate_limits().await.expect("rls");
        assert_eq!(kept[0].utilization, Some(0.0));
    }

    #[tokio::test]
    async fn usage_stays_silent_when_resets_at_jitters() {
        let r = rig().await;
        let base = Utc::now() + chrono::Duration::days(1);
        let set = |u: f64, ms: i64| RateLimit {
            window: "seven_day".into(),
            status: None,
            utilization: Some(u),
            resets_at: Some(base + chrono::Duration::milliseconds(ms)),
            observed_at: Utc::now(),
        };
        r.store.upsert_rate_limit(set(0.85, 0)).await.expect("rl");
        assert_eq!(r.reasons(Utc::now()).await, ["usage"]);
        for (u, ms) in [(0.849, 484), (0.85, -313), (0.849, 258), (0.85, 441)] {
            r.store.upsert_rate_limit(set(u, ms)).await.expect("rl");
            assert!(r.reasons(Utc::now()).await.is_empty(), "{u} {ms}");
        }
    }

    #[tokio::test]
    async fn main_moving_alone_does_not_wake() {
        let r = rig().await;
        assert!(r.reasons(Utc::now()).await.is_empty());
        git(
            r.repo.path(),
            &["commit", "-q", "--allow-empty", "-m", "two"],
        );
        assert!(r.reasons(Utc::now()).await.is_empty());
    }

    #[tokio::test]
    async fn incident_created_wakes_but_feature_task_does_not() {
        let r = rig().await;
        // Feature task creation should not wake
        r.event(
            event_kind::TASK_CREATED,
            None,
            json!({"task": "br-1234", "kind": "feature", "state": "open"}),
        )
        .await;
        assert!(r.reasons(Utc::now()).await.is_empty());

        // Incident task creation should wake
        r.event(
            event_kind::TASK_CREATED,
            None,
            json!({"task": "br-5678", "kind": "incident", "state": "open"}),
        )
        .await;
        assert_eq!(r.reasons(Utc::now()).await, ["incident_created"]);
    }

    #[test]
    fn waiter_grace() {
        let t0 = Utc::now();
        let grace = Duration::from_secs(120);
        let w = Waiters::new(t0);
        let later = |s: i64| t0 + chrono::Duration::seconds(s);
        // Never waited: measured from the start, or the session's launch if later.
        assert_eq!(w.absent_since(later(60), grace, t0), None);
        assert_eq!(w.absent_since(later(200), grace, t0), Some(t0));
        assert_eq!(w.absent_since(later(200), grace, later(150)), None);
        // An open request is a waiter however long it lasts; closing it starts the grace.
        let g = w.opened();
        assert_eq!(w.absent_since(later(10_000), grace, t0), None);
        drop(g);
        assert_eq!(w.absent_since(Utc::now(), grace, t0), None);
        let gone = Utc::now() + chrono::Duration::seconds(300);
        assert!(w.absent_since(gone, grace, t0).is_some());
    }

    #[test]
    fn principal_waiter_grace() {
        let t0 = Utc::now();
        let grace = Duration::from_secs(120);
        let w = Waiters::new(t0);
        let aide = "external:aide";
        let later = |s: i64| t0 + chrono::Duration::seconds(s);
        assert_eq!(w.principal_absent_since(aide, later(60), grace, t0), None);
        assert_eq!(
            w.principal_absent_since(aide, later(200), grace, t0),
            Some(t0)
        );
        // Open: present. Closed by itself: the grace starts then.
        let (g, _rx) = w.principal_opened(aide, Some("1"));
        assert_eq!(
            w.principal_absent_since(aide, later(10_000), grace, t0),
            None
        );
        drop(g);
        let gone = Utc::now() + chrono::Duration::seconds(300);
        assert!(w.principal_absent_since(aide, gone, grace, t0).is_some());
        // Another target's wait doesn't count.
        let (_g2, _rx2) = w.principal_opened("external:advisor", None);
        assert!(w.principal_absent_since(aide, gone, grace, t0).is_some());
        // `--stop` is on purpose, for this session; a later session starts afresh.
        w.end_principal_waits(aide, None);
        assert_eq!(w.principal_absent_since(aide, gone, grace, t0), None);
        let launch = Utc::now() + chrono::Duration::seconds(1);
        assert!(
            w.principal_absent_since(aide, gone, grace, launch)
                .is_some()
        );
    }
}
