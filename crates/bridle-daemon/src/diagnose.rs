//! What state is an agent or interactive session in, and why (br-abnq). One diagnosis for
//! `bridle agent status` and the stall detector (br-446k).
//!
//! Sources: the process table, the waiter registry, the session registry, the orchestrator pid
//! file, the store (spawned agents, unread mail) and Claude Code's own session record. Where they
//! disagree or one is missing the verdict is `unknown`; it never guesses that all is well.

use std::collections::HashSet;
use std::path::PathBuf;

use bridle_api::types::{Agent, AgentState, AgentStatusReport, SessionInfo, Verdict};
use bridle_claude::session_record::{self, SessionRecord, TranscriptTail};
use chrono::{DateTime, Duration, Utc};

use crate::containment::{self, ProcInfo};
use crate::server::AppState;
use crate::store::{ListMessages, StoreError};
use crate::wake::ORCHESTRATOR;

/// A session's turn with no sign of activity for this long is stuck.
const SILENT_SESSION: Duration = Duration::minutes(15);
/// The reasons the stall watch tells apart (the last two are prefixes).
pub(crate) const NO_WAITER: &str = "turn over and no waiter open";
pub(crate) const STOPPED: &str = "turn over and the waiter was stopped on purpose";
pub(crate) const SILENT: &str = "in a turn with no activity";
pub(crate) const NO_RECORD: &str = "no Claude Code session record";
/// How `bridle agent status` names a listener that is missing.
pub(crate) const NO_LISTENER: &str = "none";

/// Waiters reconnect after a daemon restart; before this a missing one proves nothing.
pub(crate) const DAEMON_YOUNG: Duration = Duration::seconds(60);

/// Whether anything would wake the session if mail arrived.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Listener {
    /// A wait is open from this session.
    Open,
    /// A wait is open under this identity (identities are shared), not from this session.
    OtherSession,
    /// The orchestrator's waiter was noted on another project's daemon.
    Elsewhere(String),
    /// Ended with `--stop`.
    Stopped,
    None,
}

impl Listener {
    fn describe(&self) -> String {
        match self {
            Listener::Open => "waiter open from this session".into(),
            Listener::OtherSession => {
                "a waiter is open for this identity, not from this session".into()
            }
            Listener::Elsewhere(p) => format!("waiter noted on project {p}'s daemon"),
            Listener::Stopped => "none (stopped with --stop)".into(),
            Listener::None => NO_LISTENER.into(),
        }
    }
}

type Verdicted = (Verdict, Option<String>);

fn stuck(why: impl Into<String>) -> Verdicted {
    (Verdict::Stuck, Some(why.into()))
}

fn unknown(why: impl Into<String>) -> Verdicted {
    (Verdict::Unknown, Some(why.into()))
}

fn blocked(waiting_for: Option<&str>) -> Verdicted {
    match waiting_for {
        Some("permission prompt") => stuck("permission prompt"),
        Some("input needed") => stuck("question dialog"),
        other => stuck(format!("waiting for {}", other.unwrap_or("something"))),
    }
}

/// An interactive session's verdict; `record` is Claude Code's, `daemon_young` is true just after
/// a daemon start.
pub(crate) fn session_verdict(
    record: Option<&SessionRecord>,
    listener: &Listener,
    daemon_young: bool,
    silent_for: Option<Duration>,
) -> Verdicted {
    let Some(record) = record else {
        return unknown(format!(
            "{NO_RECORD} (it may be at the folder-trust dialog, or not running claude)"
        ));
    };
    let status = record.status.as_deref();
    match status {
        Some("waiting") => blocked(record.waiting_for.as_deref()),
        Some("busy") => match silent_for.filter(|d| *d >= SILENT_SESSION) {
            Some(d) => stuck(format!("{SILENT} for {}m", d.num_minutes())),
            None => (Verdict::Working, None),
        },
        Some(s @ ("idle" | "shell")) => match listener {
            Listener::Open if s == "shell" => (Verdict::Listening, None),
            Listener::Open => unknown("a waiter is open but Claude Code shows no background task"),
            Listener::OtherSession => {
                unknown("turn over; the open waiter is not from this session")
            }
            Listener::Elsewhere(p) => unknown(format!(
                "turn over; the waiter was noted on project {p}: ask there (--project {p})"
            )),
            Listener::Stopped => stuck(STOPPED),
            Listener::None if daemon_young => {
                unknown("no waiter yet, but the daemon has only just started")
            }
            Listener::None => stuck(NO_WAITER),
        },
        Some(other) => unknown(format!("unrecognised Claude Code status {other:?}")),
        None => unknown("the session record has no status"),
    }
}

/// A spawned agent's verdict. The daemon delivers to it on stdin, so idle is listening.
/// `silent_for` is set when a working agent has passed `stall_after`.
pub(crate) fn agent_verdict(
    state: AgentState,
    record: Option<&SessionRecord>,
    silent_for: Option<Duration>,
) -> Verdicted {
    let status = record.and_then(|r| r.status.as_deref());
    match state {
        AgentState::Stopped | AgentState::Exited | AgentState::Crashed | AgentState::Lost => {
            (Verdict::NotRunning, Some(state.to_string()))
        }
        _ if status == Some("waiting") => blocked(record.and_then(|r| r.waiting_for.as_deref())),
        AgentState::Starting | AgentState::Stopping => (Verdict::Working, Some(state.to_string())),
        AgentState::Working => match (silent_for, status) {
            (Some(d), _) => stuck(format!("{SILENT} for {}m", d.num_minutes())),
            (None, Some("idle" | "shell")) => {
                unknown("the daemon says working, Claude Code says the turn is over")
            }
            _ => (Verdict::Working, None),
        },
        AgentState::Idle if status == Some("busy") => {
            unknown("the daemon says idle, Claude Code says busy")
        }
        AgentState::Idle => (Verdict::Listening, None),
    }
}

/// The record of the claude that is `pid` or below it (a launcher's child).
fn record_under<'a>(
    pid: i32,
    records: &'a [SessionRecord],
    procs: &[ProcInfo],
) -> Option<&'a SessionRecord> {
    records.iter().find(|r| r.pid == pid).or_else(|| {
        let below: HashSet<i32> = containment::descendants(pid, procs)
            .iter()
            .map(|p| p.pid)
            .collect();
        records.iter().find(|r| below.contains(&r.pid))
    })
}

fn millis(ms: Option<i64>) -> Option<DateTime<Utc>> {
    ms.and_then(DateTime::from_timestamp_millis)
}

/// What is read once for all reports.
struct Sources {
    config: Option<PathBuf>,
    records: Vec<SessionRecord>,
    procs: Vec<ProcInfo>,
    home: PathBuf,
}

impl Sources {
    async fn load(home: PathBuf) -> Self {
        tokio::task::spawn_blocking(move || {
            let config = session_record::config_dir();
            Sources {
                records: config
                    .as_deref()
                    .map(session_record::read_all)
                    .unwrap_or_default(),
                procs: containment::snapshot().unwrap_or_default(),
                config,
                home,
            }
        })
        .await
        .expect("reading status sources panicked")
    }

    fn tail(&self, record: Option<&SessionRecord>) -> TranscriptTail {
        match (&self.config, record) {
            (Some(c), Some(r)) => session_record::transcript_tail(c, r),
            _ => TranscriptTail::default(),
        }
    }

    /// How long since a session last showed activity: its context file, transcript or status.
    fn silent_for(
        &self,
        record: Option<&SessionRecord>,
        context_at: Option<DateTime<Utc>>,
    ) -> Option<Duration> {
        let record = record?;
        let transcript = self
            .config
            .as_deref()
            .and_then(|c| session_record::transcript_modified(c, record))
            .map(DateTime::<Utc>::from);
        let last = [context_at, transcript, millis(record.status_updated_at)]
            .into_iter()
            .flatten()
            .max()?;
        Some(Utc::now() - last)
    }

    /// The statusline's context reading for a claude session, and when it last wrote it.
    fn context(&self, record: Option<&SessionRecord>) -> (Option<u64>, Option<DateTime<Utc>>) {
        let Some(id) = record
            .and_then(|r| r.session_id.as_deref())
            .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        else {
            return (None, None);
        };
        let file = self.home.join("context").join(id);
        let tokens = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| t.trim().parse().ok());
        let at = std::fs::metadata(&file)
            .and_then(|m| m.modified())
            .ok()
            .map(DateTime::<Utc>::from);
        (tokens, at)
    }
}

/// Fills the parts every report has: claude's status, the transcript and unread mail.
async fn common(
    state: &AppState,
    sources: &Sources,
    record: Option<&SessionRecord>,
    recipient: &str,
    report: &mut AgentStatusReport,
) -> Result<(), StoreError> {
    if let Some(r) = record {
        report.claude_status = r.status.as_ref().map(|s| match &r.waiting_for {
            Some(w) => format!("{s} ({w})"),
            None => s.clone(),
        });
        report.claude_status_since = millis(r.status_updated_at);
        if report.started_at.is_none() {
            report.started_at = millis(r.started_at);
        }
    }
    let tail = sources.tail(record);
    let status = record.and_then(|r| r.status.as_deref());
    if status == Some("waiting")
        && let Some(call) = tail.pending_tool
    {
        report.notes.push(format!("blocked on {call}"));
    }
    if status != Some("busy")
        && let Some(err) = tail.api_error
    {
        report
            .notes
            .push(format!("last turn ended in an API error: {err}"));
    }
    let unread = state
        .store
        .list_messages(ListMessages {
            to: Some(recipient.to_string()),
            from: None,
            unread: true,
            limit: None,
        })
        .await?;
    report.unread = unread.len() as u32;
    report.oldest_unread_at = unread.first().map(|m| m.created_at);
    let budget = state.governor.snapshot().default.state;
    if budget != bridle_api::types::GovernorState::Normal {
        report
            .notes
            .push(format!("usage budget: {budget:?}").to_lowercase());
    }
    if state.manager.held() {
        report.notes.push("the daemon is held".into());
    }
    if state.manager.draining() {
        report
            .notes
            .push("the daemon is draining for a restart".into());
    }
    Ok(())
}

fn context_step(state: &AppState, identity: &str, tokens: Option<u64>) -> Option<String> {
    let tokens = tokens?;
    let steps = state.sessions.steps(identity);
    let past = steps.iter().rev().find(|&&s| tokens >= s);
    let next = steps.iter().find(|&&s| tokens < s);
    let k = |t: &u64| format!("{}k", t / 1000);
    Some(match (past, next) {
        (Some(p), Some(n)) => format!("past {}, next {}", k(p), k(n)),
        (Some(p), None) => format!("past the hard limit {}", k(p)),
        (None, Some(n)) => format!("below {}", k(n)),
        (None, None) => return None,
    })
}

fn blank(name: &str, kind: &str) -> AgentStatusReport {
    AgentStatusReport {
        name: name.to_string(),
        kind: kind.to_string(),
        verdict: Verdict::Unknown,
        why: None,
        pid: None,
        pane: None,
        started_at: None,
        context_tokens: None,
        context_step: None,
        handover: None,
        claude_status: None,
        claude_status_since: None,
        listener: None,
        unread: 0,
        oldest_unread_at: None,
        last_activity: None,
        notes: Vec::new(),
    }
}

fn set(report: &mut AgentStatusReport, (verdict, why): Verdicted) {
    report.verdict = verdict;
    report.why = why;
}

fn listener(state: &AppState, target: &str, session: &str, started: DateTime<Utc>) -> Listener {
    let (mine, stopped) = state.waiters.wait_status(target, Some(session));
    // A stop from before this session started was for an earlier one.
    let stopped = stopped && !state.waiters.stale_stop(target, started);
    if mine {
        Listener::Open
    } else if state.waiters.is_waiting(target) {
        Listener::OtherSession
    } else if stopped {
        Listener::Stopped
    } else {
        Listener::None
    }
}

async fn session_report(
    state: &AppState,
    sources: &Sources,
    info: &SessionInfo,
    alive: bool,
) -> Result<AgentStatusReport, StoreError> {
    let record = record_under(info.pid, &sources.records, &sources.procs);
    let target = format!("external:{}", info.identity);
    let mut r = blank(&info.identity, "session");
    r.pid = Some(info.pid);
    r.pane = info.pane.clone();
    r.started_at = Some(info.started_at);
    r.context_tokens = info.tokens;
    r.context_step = context_step(state, &info.identity, info.tokens);
    r.handover = state.sessions.handover(info.pid);
    r.last_activity = info.last_activity;
    let listener = listener(state, &target, &info.pid.to_string(), info.started_at);
    r.listener = Some(listener.describe());
    let young = Utc::now() - state.started_at < DAEMON_YOUNG;
    let verdict = if alive {
        let silent = sources.silent_for(record, info.last_activity);
        session_verdict(record, &listener, young, silent)
    } else {
        (Verdict::NotRunning, Some("its process is gone".into()))
    };
    set(&mut r, verdict);
    common(state, sources, record, &target, &mut r).await?;
    Ok(r)
}

/// The orchestrator is not in the session registry: it is known by its pid file.
async fn orchestrator_report(
    state: &AppState,
    sources: &Sources,
) -> Result<Option<AgentStatusReport>, StoreError> {
    let Some(pid) = std::fs::read_to_string(state.bridle_home.join("orchestrator.pid"))
        .ok()
        .and_then(|t| crate::orchestrator::live_recorded_pid(&t))
    else {
        return Ok(None);
    };
    let record = record_under(pid, &sources.records, &sources.procs);
    let mut r = blank("orchestrator", "orchestrator");
    r.pid = Some(pid);
    (r.context_tokens, r.last_activity) = sources.context(record);
    r.context_step = context_step(state, "orchestrator", r.context_tokens);
    let listener = if state.waiters.is_waiting(ORCHESTRATOR) {
        Listener::Open
    } else {
        match crate::wake::orchestrator_waiter(&state.bridle_home) {
            Some(p) if p != state.project => Listener::Elsewhere(p),
            _ if state.waiters.wait_status(ORCHESTRATOR, None).1 => Listener::Stopped,
            _ => Listener::None,
        }
    };
    r.listener = Some(listener.describe());
    let young = Utc::now() - state.started_at < DAEMON_YOUNG;
    let silent = sources.silent_for(record, r.last_activity);
    set(&mut r, session_verdict(record, &listener, young, silent));
    if let Some(h) = state.handover.hold() {
        r.notes.push(format!(
            "the orchestrator is held: {}",
            h.reason.as_deref().unwrap_or("no reason given")
        ));
    }
    common(state, sources, record, ORCHESTRATOR, &mut r).await?;
    Ok(Some(r))
}

async fn agent_report(
    state: &AppState,
    sources: &Sources,
    agent: &Agent,
) -> Result<AgentStatusReport, StoreError> {
    let running = agent.state.is_running();
    let record = agent
        .pid
        .filter(|_| running)
        .and_then(|pid| record_under(pid, &sources.records, &sources.procs));
    let mut r = blank(&agent.name, "agent");
    r.pid = agent.pid.filter(|_| running);
    r.context_tokens = agent.context_tokens;
    r.context_step = context_step(state, &agent.name, agent.context_tokens);
    r.last_activity = agent.last_event_at;
    let since = agent.last_event_at.or(agent.turn_started_at);
    let mut silent_for = since.map(|t| Utc::now() - t).filter(|d| {
        agent.state == AgentState::Working
            && d.to_std().is_ok_and(|d| d >= state.manager.stall_after())
    });
    // A long stop check is silent but not a stall.
    if silent_for.is_some() {
        let cwd = agent.cwd.clone();
        if tokio::task::spawn_blocking(move || crate::supervisor::stop_check_running(&cwd))
            .await
            .unwrap_or(false)
        {
            silent_for = None;
        }
    }
    set(&mut r, agent_verdict(agent.state, record, silent_for));
    common(state, sources, record, &agent.id, &mut r).await?;
    Ok(r)
}

/// Every running agent and session, or those called `name` (an agent's name or id, a session's
/// identity or Claude Code name, `orchestrator`). Empty when nothing has that name.
pub(crate) async fn reports(
    state: &AppState,
    name: Option<&str>,
) -> Result<Vec<AgentStatusReport>, StoreError> {
    let name = name.map(|n| n.strip_prefix("external:").unwrap_or(n));
    let sources = Sources::load(state.bridle_home.clone()).await;
    let mut out = Vec::new();
    match name {
        Some(n) => {
            if let Some(agent) = state.store.get_agent(n).await? {
                return Ok(vec![agent_report(state, &sources, &agent).await?]);
            }
        }
        None => {
            for agent in state.store.list_agents(false).await? {
                if agent.state.is_running() {
                    out.push(agent_report(state, &sources, &agent).await?);
                }
            }
        }
    }
    let sessions = state.sessions.with_starts();
    let checks: Vec<(i32, String)> = sessions.iter().map(|(i, s)| (i.pid, s.clone())).collect();
    let alive = tokio::task::spawn_blocking(move || containment::are_same_processes(&checks))
        .await
        .unwrap_or_default();
    for (i, (info, _)) in sessions.iter().enumerate() {
        let named = name.is_none_or(|n| {
            info.identity == n
                || record_under(info.pid, &sources.records, &sources.procs)
                    .is_some_and(|r| r.name.as_deref() == Some(n))
        });
        if named {
            let alive = alive.get(i).copied().unwrap_or(true);
            out.push(session_report(state, &sources, info, alive).await?);
        }
    }
    let orchestrator = orchestrator_report(state, &sources).await?;
    match (name, orchestrator) {
        (None, Some(o)) => out.push(o),
        (Some("orchestrator"), Some(o)) => out.push(o),
        (Some("orchestrator"), None) => {
            let mut r = blank("orchestrator", "orchestrator");
            set(
                &mut r,
                (
                    Verdict::NotRunning,
                    Some("no live process in orchestrator.pid on this machine".into()),
                ),
            );
            out.push(r);
        }
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(status: &str, waiting_for: Option<&str>) -> SessionRecord {
        SessionRecord {
            status: Some(status.into()),
            waiting_for: waiting_for.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn session_verdicts() {
        use Listener as L;
        let v = |r: &SessionRecord, l: L| session_verdict(Some(r), &l, false, None);
        assert_eq!(
            v(&record("waiting", Some("permission prompt")), L::Open),
            stuck("permission prompt")
        );
        assert_eq!(
            v(&record("waiting", Some("input needed")), L::None),
            stuck("question dialog")
        );
        assert_eq!(v(&record("busy", None), L::None).0, Verdict::Working);
        assert_eq!(v(&record("shell", None), L::Open).0, Verdict::Listening);
        assert_eq!(v(&record("idle", None), L::Open).0, Verdict::Unknown);
        assert_eq!(v(&record("shell", None), L::None).0, Verdict::Stuck);
        assert_eq!(
            v(&record("shell", None), L::OtherSession).0,
            Verdict::Unknown
        );
        assert_eq!(v(&record("new", None), L::Open).0, Verdict::Unknown);
        assert_eq!(
            session_verdict(None, &L::Open, false, None).0,
            Verdict::Unknown
        );
        assert_eq!(
            session_verdict(Some(&record("idle", None)), &L::None, true, None).0,
            Verdict::Unknown
        );
    }

    #[test]
    fn a_silent_turn_is_stuck_after_fifteen_minutes() {
        let v = |m| {
            let silent = Some(Duration::minutes(m));
            session_verdict(Some(&record("busy", None)), &Listener::None, false, silent).0
        };
        assert_eq!(v(14), Verdict::Working);
        assert_eq!(v(15), Verdict::Stuck);
    }

    #[test]
    fn agent_verdicts() {
        let v = agent_verdict;
        assert_eq!(v(AgentState::Exited, None, None).0, Verdict::NotRunning);
        assert_eq!(v(AgentState::Idle, None, None).0, Verdict::Listening);
        assert_eq!(v(AgentState::Working, None, None).0, Verdict::Working);
        assert_eq!(
            v(AgentState::Working, None, Some(Duration::minutes(12))).0,
            Verdict::Stuck
        );
        let idle = record("idle", None);
        assert_eq!(
            v(AgentState::Working, Some(&idle), None).0,
            Verdict::Unknown
        );
    }
}
