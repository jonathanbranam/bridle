//! The axum HTTP + SSE API. Every route in docs/design/agent-host/api.md.

use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use bridle_api::types::{
    AddQueueTierRequest, Agent, AllocPortRequest, AnswerQuestionRequest, ApiErrorResponse,
    AskQuestionRequest, BudgetHoldRequest, BudgetOverrideRequest, BudgetStatus, Conflict,
    ConnectBackRequest, ConnectBackResponse, DoneTicketRequest, DropTicketRequest, Edge, EdgeKind,
    EditTicketRequest, ErrorBody, Event, EventQuery, ForwardAck, ForwardRequest, ForwardState,
    Handover, Health, HelloRequest, HoldStatus, HotFixOverrideRequest, ImpactCheckRequest,
    ImpactReport, Interaction, InteractionsQuery, InteractiveUsageRow, InterruptRequest,
    MaxWorkersRequest, MergeProbe, Message, MessageKind, MessageQuery, MessageState,
    MigrationRecord, NewEdgeRequest, NewTicketRequest, NoteTicketRequest, OpenQuestion,
    OutboxSendRequest, OverlapLevel, PeerTokenCreateRequest, PortAllocation, PrincipalKind,
    ProbeOutcome, ProbeRequest, ProbeResult, Queue, Queued, RateLimit, RateLimitPoint,
    RebuildResponse, RemoveEdgeQuery, RemoveQuery, RenewRequest, ResolveConflictRequest,
    ResumeRequest, ScheduleOverrideStatus, SendRequest, SetImpactRequest, SetKindRequest,
    SetPriorityRequest, SetQueueRequest, SetSummaryRequest, ShutdownResponse, SpawnRequest, Status,
    StatusLineReport, StopRequest, SubmitTicketRequest, Ticket, TicketQuery, TicketState,
    TokenCreateRequest, TokenCreated, TokenInfo, TranscriptLine, TranscriptQuery, Usage,
    UsageBreakdown, UsageBreakdownQuery, UsageGroupBy, UsageGroups, UsageGroupsQuery,
    UsageHistoryQuery, UsageInstance, UsageInstancesQuery, UsagePeriods, UsagePeriodsQuery,
    UsageSeries, UsageSeriesQuery, UsageSessionTurn, UsageSessions, UsageSessionsQuery, Verdict,
    WakeResponse, When, WindowStatus, WriteHandoverRequest, event_kind,
};
use bridle_api::types::{
    PeerSubmitRequest, PeerWatchRequest, PrincipalId, RemoteSubmitRequest, RemoteWatchRequest,
    Schedule, ScheduleAddRequest, ScheduleListQuery, ThreadEntryKind,
};
use chrono::{DateTime, Utc};
use futures::Stream;
use serde::Deserialize;
use tokio::sync::watch;

use crate::events::Emitter;
use crate::orchestrator::{Incidents, RealIncidents};
use crate::paths::Workspace;
use crate::sender::REMOTE_WATCHER;
use crate::stalls;
use crate::store::{ListMessages, Principal, Store, StoreError};
use crate::supervisor::{AgentManager, SupervisorError, ToTarget};
use crate::tasks::{TicketError, TicketManager};

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub manager: AgentManager,
    pub emitter: Emitter,
    pub workspace: Workspace,
    pub project: String,
    /// br-36a3: counts 401s from role tokens the credentials file holds.
    pub token_watch: std::sync::Arc<crate::token_watch::TokenWatch>,
    pub repo: String,
    pub url: String,
    pub version: String,
    pub started_at: chrono::DateTime<Utc>,
    pub pid: i32,
    pub shutdown_tx: watch::Sender<bool>,
    /// Set by `POST /v1/restart` before it triggers shutdown: `run` execs instead of exiting.
    pub restart_requested: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub upgrader: crate::upgrade::Upgrader,
    /// `[daemon] self_upgrade`.
    pub self_upgrade: crate::config::SelfUpgrade,
    /// `[daemon] release_repo`.
    pub release_repo: Option<String>,
    /// `[daemon] self_upgrade_min_interval`.
    pub self_upgrade_min_interval: std::time::Duration,
    /// How long a drain waits before it wakes the orchestrator (once).
    pub drain_wake_after: std::time::Duration,
    /// `[schedule] timezone`: the zone a schedule gets when it names none.
    pub schedule_timezone: String,
    pub governor: crate::governor::Governor,
    pub ci: crate::ci::CiWatcher,
    pub wakes: std::sync::Arc<crate::wake::Wakes>,
    pub waiters: std::sync::Arc<crate::wake::Waiters>,
    /// How long a message sent to an external with no waiter may sit unread before its sender
    /// is told.
    pub unread_note_after: std::time::Duration,
    /// `[orchestrator] waiter_grace`: how long a turn may be over with no waiter open.
    pub waiter_grace: std::time::Duration,
    pub stalls: std::sync::Arc<std::sync::Mutex<stalls::Watch>>,
    pub handover: std::sync::Arc<crate::orchestrator::Handover>,
    pub sessions: std::sync::Arc<crate::sessions::Sessions>,
    pub tasks: TicketManager,
    pub doc_watch: crate::doc_watch::DocWatcher,
    pub ports: crate::config::PortsConfig,
    /// `[daemon] stop_grace`; shutdown's cap on stopping agents is this + 5 s.
    pub stop_grace: std::time::Duration,
    /// The machine's `~/.bridle`, where `prompts.jsonl` lives.
    pub bridle_home: std::path::PathBuf,
    /// `[branches] integration`, the branch `probe` merges against.
    pub integration: String,
    /// `[integration] check`, run by `bridle land`.
    pub integration_check: Option<String>,
    /// `[integration] check_skip_paths`: paths whose changes on the integration branch during a
    /// check don't fail the landing.
    pub check_skip_paths: Vec<String>,
    /// `[worktrees] setup` and its timeout, run in the land's check worktree before the check
    /// (br-3stk), so a JS project has its `node_modules` there.
    pub check_setup: Option<(String, std::time::Duration)>,
    /// Background build in the integration worktree after each land (`[integration] warm_build`).
    pub warm_build: crate::warm_build::WarmBuild,
    /// Held for the length of a landing: one at a time.
    pub landing: std::sync::Arc<tokio::sync::Mutex<()>>,
    /// Lands in progress (check, merge, push, done), for the restart drain (br-d7r5).
    pub lands: Lands,
    pub queue_nudge: crate::queue_nudge::QueueNudge,
    pub open_watch: crate::open_watch::OpenWatch,
    pub outbox: crate::outbox::Outbox,
}

/// How long a land holds a restart's drain: past this it no longer does (a stuck land must not
/// block the restart for good). Longer than any real check.
pub const LAND_DRAIN_CAP: std::time::Duration = std::time::Duration::from_secs(2 * 3600);

/// The lands in flight: task id and start. A land runs after its manager's turn has ended, so the
/// drain's "no agent mid-turn" does not see it; this does.
#[derive(Clone, Default)]
pub struct Lands(std::sync::Arc<std::sync::Mutex<LandsInner>>);

#[derive(Default)]
struct LandsInner {
    live: Vec<LandEntry>,
    /// Set at the drain's quiet point: a land arriving after it is refused until the restart
    /// (br-eggc), so it is never cut off by the exec.
    closed: bool,
    /// Overrides [`LAND_DRAIN_CAP`] (tests).
    cap: Option<std::time::Duration>,
}

struct LandEntry {
    n: u64,
    task: String,
    at: std::time::Instant,
    /// Process group of the land's running check, 0 when none is running.
    pgid: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

/// A land that outlasted [`LAND_DRAIN_CAP`] when the drain restarted anyway.
pub struct OverdueLand {
    pub task: String,
    pub secs: u64,
    pgid: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

impl OverdueLand {
    /// Stops the land's check and everything under it, so no orphan survives the exec holding
    /// the machine-wide test lock and the integration worktree. Only a pgid we started.
    fn stop_check(&self) {
        let pgid = self.pgid.load(std::sync::atomic::Ordering::SeqCst);
        if pgid <= 1 {
            return;
        }
        // nextest puts each test in its own group, so the group kill alone leaves them orphaned:
        // snapshot the tree under the check first, then kill the group and every descendant.
        let tree = descendants(pgid);
        if let Err(e) = nix::sys::signal::killpg(
            nix::unistd::Pid::from_raw(pgid as i32),
            nix::sys::signal::Signal::SIGKILL,
        ) {
            tracing::warn!(task = %self.task, pgid, "stopping the land's check: {e}");
        }
        for pid in tree {
            let _ = nix::sys::signal::kill(
                nix::unistd::Pid::from_raw(pid as i32),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
    }
}

/// Every process under `root` (its children, theirs, and so on), from one `ps` snapshot.
fn descendants(root: u32) -> Vec<u32> {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid="])
        .output()
    else {
        return Vec::new();
    };
    let pairs: Vec<(u32, u32)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace().map(|x| x.parse::<u32>().ok());
            Some((f.next()??, f.next()??))
        })
        .collect();
    let mut found = vec![root];
    let mut i = 0;
    while i < found.len() {
        let parent = found[i];
        for (pid, ppid) in &pairs {
            if *ppid == parent && !found.contains(pid) {
                found.push(*pid);
            }
        }
        i += 1;
    }
    found.split_off(1)
}

pub struct LandGuard(Lands, u64, std::sync::Arc<std::sync::atomic::AtomicU32>);

impl LandGuard {
    /// Where the integrator records the check's process group.
    pub fn pgid(&self) -> std::sync::Arc<std::sync::atomic::AtomicU32> {
        self.2.clone()
    }
}

impl Lands {
    /// How long a land holds the drain.
    pub fn cap(&self) -> std::time::Duration {
        self.0
            .lock()
            .expect("lands lock")
            .cap
            .unwrap_or(LAND_DRAIN_CAP)
    }

    /// Test seam: a short cap, so a test need not wait out two hours.
    pub fn set_cap(&self, cap: std::time::Duration) {
        self.0.lock().expect("lands lock").cap = Some(cap);
    }

    /// `None` once the drain has closed for the restart.
    pub fn begin(&self, task: &str) -> Option<LandGuard> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let pgid = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut g = self.0.lock().expect("lands lock");
        if g.closed {
            return None;
        }
        g.live.push(LandEntry {
            n,
            task: task.to_string(),
            at: std::time::Instant::now(),
            pgid: pgid.clone(),
        });
        Some(LandGuard(self.clone(), n, pgid))
    }

    /// Tasks whose land started no longer ago than `cap`.
    pub fn holding(&self, cap: std::time::Duration) -> Vec<String> {
        self.0
            .lock()
            .expect("lands lock")
            .live
            .iter()
            .filter(|e| e.at.elapsed() <= cap)
            .map(|e| e.task.clone())
            .collect()
    }

    /// [`Self::holding`] with how many seconds each land has run.
    pub fn holding_for(&self, cap: std::time::Duration) -> Vec<(String, u64)> {
        self.0
            .lock()
            .expect("lands lock")
            .live
            .iter()
            .filter(|e| e.at.elapsed() <= cap)
            .map(|e| (e.task.clone(), e.at.elapsed().as_secs()))
            .collect()
    }

    /// At the quiet point: if no land is within `cap`, refuse new lands from now on and return
    /// the ones past it (still running, to be reported and stopped). `None` if a land holds.
    pub fn close_if_quiet(&self, cap: std::time::Duration) -> Option<Vec<OverdueLand>> {
        let mut g = self.0.lock().expect("lands lock");
        if g.live.iter().any(|e| e.at.elapsed() <= cap) {
            return None;
        }
        g.closed = true;
        Some(
            g.live
                .iter()
                .map(|e| OverdueLand {
                    task: e.task.clone(),
                    secs: e.at.elapsed().as_secs(),
                    pgid: e.pgid.clone(),
                })
                .collect(),
        )
    }

    /// The restart did not go ahead: lands are accepted again.
    pub fn reopen(&self) {
        self.0.lock().expect("lands lock").closed = false;
    }
}

impl Drop for LandGuard {
    fn drop(&mut self) {
        self.0
            .0
            .lock()
            .expect("lands lock")
            .live
            .retain(|e| e.n != self.1);
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/status", get(status))
        .route("/v1/agent-status", get(agent_status))
        .route("/v1/agents", get(list_agents).post(spawn_agent))
        .route("/v1/agents/{id}", get(get_agent).delete(remove_agent))
        .route("/v1/agents/{id}/messages", post(send_to_agent))
        .route("/v1/agents/{id}/interrupt", post(interrupt_agent))
        .route("/v1/agents/{id}/stop", post(stop_agent))
        .route("/v1/agents/{id}/resume", post(resume_agent))
        .route("/v1/agents/{id}/renew", post(renew_agent))
        .route("/v1/agents/{id}/transcript", get(transcript))
        .route("/v1/messages", get(list_messages).post(send_message))
        .route("/v1/incidents/notice", post(incident_notice))
        .route(
            "/v1/orchestrator/hold",
            post(orchestrator_hold).delete(orchestrator_release),
        )
        .route("/v1/outbox", post(send_outbox))
        .route("/v1/schedules", get(list_schedules).post(add_schedule))
        .route("/v1/schedules/{id}", axum::routing::delete(remove_schedule))
        .route("/v1/hello", post(hello))
        .route("/v1/connect-back", post(connect_back))
        .route("/v1/watch", post(peer_watch))
        .route("/v1/watch/remote", post(remote_watch))
        .route("/v1/submit/remote", post(remote_submit))
        .route("/v1/forward/submit/ticket", post(peer_submit))
        .route("/v1/forward", post(forward))
        .route("/v1/forward/{message_id}", get(forward_state))
        .route("/v1/outbox/{id}", get(outbox_entry))
        .route("/v1/recipients", get(recipients))
        .route("/v1/messages/{id}/read", post(mark_read))
        .route("/v1/messages/{id}/unread", post(mark_unread))
        .route("/v1/events", get(list_events))
        .route("/v1/events/stream", get(events_stream))
        .route("/v1/orchestrator/wake", get(orchestrator_wake))
        .route("/v1/wake", get(principal_wake))
        .route("/v1/wake/status", get(wake_status))
        .route("/v1/wake/stop", post(stop_wake))
        .route("/v1/orchestrator/handover", post(orchestrator_handover))
        .route("/v1/sessions", get(list_sessions).post(register_session))
        .route("/v1/sessions/end", post(end_session))
        .route("/v1/sessions/keep", post(keep_session))
        .route("/v1/review/now", post(review_now))
        .route("/v1/review/add", post(review_add))
        .route("/v1/documents", get(search_documents_route))
        .route(
            "/v1/documents/{*path}",
            get(read_document_route).put(write_document_route),
        )
        .route("/v1/links/resolve", post(resolve_links_route))
        .route("/v1/specs", get(specs_route))
        .route("/v1/handovers", get(list_handovers).post(write_handover))
        .route("/v1/handovers/latest", get(latest_handover))
        .route("/v1/handovers/{id}", get(get_handover))
        .route("/v1/interactions", get(interactions))
        .route("/v1/usage", get(usage))
        .route("/v1/usage/breakdown", get(usage_breakdown))
        .route("/v1/usage/history", get(usage_history))
        .route("/v1/usage/periods", get(usage_periods))
        .route("/v1/usage/groups", get(usage_groups))
        .route("/v1/usage/agents", get(usage_instances))
        .route("/v1/usage/sessions", get(usage_session_list))
        .route(
            "/v1/usage/sessions/{agent_id}/{session_id}/turns",
            get(usage_session_turns),
        )
        .route("/v1/usage/agents/{agent_id}/series", get(usage_series))
        .route("/v1/statusline", post(report_statusline))
        .route("/v1/budget", get(budget))
        .route("/v1/budget/hold", post(budget_hold))
        .route("/v1/budget/release", post(budget_release))
        .route("/v1/budget/override", post(budget_override))
        .route("/v1/budget/override/clear", post(budget_override_clear))
        .route("/v1/budget/max-workers", post(budget_max_workers))
        .route("/v1/tokens/peer", post(create_peer_token))
        .route("/v1/tokens", get(list_tokens).post(create_token))
        .route("/v1/tokens/{name}", axum::routing::delete(revoke_token))
        // /v1/tasks is the pre-rename path (22ab step 9); both reach the same handlers for one release.
        .route("/v1/tickets", get(list_tasks).post(new_task))
        .route("/v1/tasks", get(list_tasks).post(new_task))
        .route("/v1/tickets/submit", post(submit_task))
        .route("/v1/tasks/submit", post(submit_task))
        .route("/v1/tickets/{id}", get(get_task).patch(edit_task))
        .route("/v1/tasks/{id}", get(get_task).patch(edit_task))
        .route("/v1/tickets/{id}/ready", post(ready_task))
        .route("/v1/tasks/{id}/ready", post(ready_task))
        .route("/v1/tickets/{id}/plan", post(plan_task))
        .route("/v1/tasks/{id}/plan", post(plan_task))
        .route("/v1/tickets/{id}/drop", post(drop_task))
        .route("/v1/tasks/{id}/drop", post(drop_task))
        .route("/v1/tickets/{id}/done", post(done_task))
        .route("/v1/tasks/{id}/done", post(done_task))
        .route("/v1/tickets/{id}/land", post(land_task))
        .route("/v1/tasks/{id}/land", post(land_task))
        .route("/v1/push", post(push_integration))
        .route("/v1/tickets/{id}/summary", post(set_summary))
        .route("/v1/tasks/{id}/summary", post(set_summary))
        .route("/v1/tickets/{id}/priority", post(set_priority))
        .route("/v1/tasks/{id}/priority", post(set_priority))
        .route("/v1/tickets/{id}/kind", post(set_kind))
        .route("/v1/tasks/{id}/kind", post(set_kind))
        .route("/v1/tickets/{id}/impact", post(set_impact))
        .route("/v1/tasks/{id}/impact", post(set_impact))
        .route("/v1/impact/check", post(impact_check))
        .route("/v1/probe", post(probe))
        .route("/v1/ports", get(list_ports).post(alloc_port))
        .route("/v1/ports/{port}/release", post(release_port))
        .route("/v1/conflicts", get(list_conflicts))
        .route("/v1/conflicts/{id}/resolve", post(resolve_conflict))
        .route("/v1/tickets/{id}/hold", post(hold_task))
        .route("/v1/tickets/{id}/unhold", post(unhold_task))
        .route("/v1/tickets/{id}/built", post(built_task))
        .route("/v1/tickets/{id}/stage-land", post(stage_land))
        .route("/v1/tickets/{id}/send-back", post(send_back_task))
        .route("/v1/tickets/{id}/reopen", post(reopen_task))
        .route("/v1/tasks/{id}/reopen", post(reopen_task))
        .route("/v1/tickets/{id}/ask", post(ask_task))
        .route("/v1/tasks/{id}/ask", post(ask_task))
        .route("/v1/tickets/{id}/answer", post(answer_task))
        .route("/v1/tasks/{id}/answer", post(answer_task))
        .route("/v1/tickets/{id}/note", post(note_task))
        .route("/v1/tasks/{id}/note", post(note_task))
        .route(
            "/v1/tickets/{id}/hot-fix-urgent-override",
            post(hot_fix_urgent_override),
        )
        .route("/v1/tickets/{id}/watch", post(watch_task))
        .route("/v1/tasks/{id}/watch", post(watch_task))
        .route("/v1/tickets/{id}/unwatch", post(unwatch_task))
        .route("/v1/tasks/{id}/unwatch", post(unwatch_task))
        .route("/v1/tickets/{id}/claim", post(claim_task))
        .route("/v1/tasks/{id}/claim", post(claim_task))
        .route("/v1/tickets/{id}/release", post(release_task))
        .route("/v1/tasks/{id}/release", post(release_task))
        .route("/v1/questions", get(list_open_questions))
        .route(
            "/v1/edges",
            get(list_edges).post(add_edge).delete(remove_edge),
        )
        .route("/v1/queue", get(get_queue).post(set_queue))
        .route("/v1/queue/tiers", post(add_queue_tier))
        .route("/v1/migrations", post(record_migration))
        .route("/v1/rebuild", post(rebuild))
        .route("/v1/shutdown", post(shutdown))
        .route("/v1/restart", post(restart))
        .route("/v1/restart/hold", post(restart_hold))
        .route("/v1/project/hold", post(project_hold))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ))
        .with_state(state)
}

// ---------- errors ----------

pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
    pub(crate) fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", msg)
    }
    fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", msg)
    }
    pub(crate) fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ApiErrorResponse {
                error: ErrorBody {
                    code: self.code.to_string(),
                    message: self.message,
                },
            }),
        )
            .into_response()
    }
}

impl From<StoreError> for ApiError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound(m) => ApiError::not_found(m),
            StoreError::Conflict(m) => ApiError::new(StatusCode::CONFLICT, "conflict", m),
            StoreError::ShuttingDown => ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "shutting_down",
                "daemon is shutting down".to_string(),
            ),
            other => ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                other.to_string(),
            ),
        }
    }
}

impl From<SupervisorError> for ApiError {
    fn from(e: SupervisorError) -> Self {
        match e {
            SupervisorError::NotFound(m) => ApiError::not_found(m),
            SupervisorError::Conflict(m) => ApiError::new(StatusCode::CONFLICT, "conflict", m),
            SupervisorError::BadRequest(m) => ApiError::bad_request(m),
            SupervisorError::AgentNotRunning(m) => {
                ApiError::new(StatusCode::CONFLICT, "agent_not_running", m)
            }
            SupervisorError::Internal(m) => {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", m)
            }
        }
    }
}

impl From<TicketError> for ApiError {
    fn from(e: TicketError) -> Self {
        match e {
            TicketError::NotFound(m) => ApiError::not_found(m),
            TicketError::Conflict(m) => ApiError::new(StatusCode::CONFLICT, "conflict", m),
            TicketError::BadRequest(m) => ApiError::bad_request(m),
            TicketError::Internal(m) => {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", m)
            }
        }
    }
}

// ---------- auth ----------

/// Whether a token-less request is let in as `local`: a read whose peer is
/// on loopback.
fn grants_local(method: &axum::http::Method, peer: Option<std::net::SocketAddr>) -> bool {
    matches!(method, &axum::http::Method::GET | &axum::http::Method::HEAD)
        && peer.is_some_and(|p| p.ip().is_loopback())
}

async fn auth_middleware(
    State(state): State<AppState>,
    mut req: axum::extract::Request,
    next: Next,
) -> Response {
    if req.uri().path() == "/v1/health" {
        return next.run(req).await;
    }
    let token = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let Some(token) = token else {
        // docs/design/agent-host/principals.md, "Read access without a
        // token": a read from this machine needs no token. The peer address
        // comes from the TCP handshake, so it can't be spoofed; a missing
        // one (not served with connect info) fails closed.
        let peer = req
            .extensions()
            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
            .map(|c| c.0);
        if grants_local(req.method(), peer) {
            req.extensions_mut().insert(Principal {
                id: "local".to_string(),
                kind: PrincipalKind::Local,
            });
            return next.run(req).await;
        }
        return ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing bearer token",
        )
        .into_response();
    };
    match state.store.authenticate(&token).await {
        Ok(Some(principal))
            if principal.kind == PrincipalKind::Peer
                && !(req.uri().path().starts_with("/v1/forward")
                    || req.uri().path() == "/v1/hello"
                    || req.uri().path() == "/v1/connect-back"
                    || req.uri().path() == "/v1/watch") =>
        {
            ApiError::forbidden("a peer token may only forward mail and register watches")
                .into_response()
        }
        Ok(Some(principal)) => {
            if principal.id == "human" {
                state
                    .token_watch
                    .human_authenticated(std::time::Instant::now());
            }
            let principal = named_advisor(principal, req.headers());
            let from = sender_project(&state, &principal, req.headers());
            let sender = crate::sender::Sender {
                principal: principal.id.clone(),
                project: from.0.clone(),
                here: state.project.clone(),
                forwardable: from.0.as_deref().is_some_and(|p| {
                    p != state.project && state.outbox.check_destination(p).is_ok()
                }),
            };
            req.extensions_mut().insert(from);
            req.extensions_mut().insert(principal);
            crate::sender::SENDER.scope(sender, next.run(req)).await
        }
        Ok(None) => {
            note_rejected_role(&state, token).await;
            ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "invalid token").into_response()
        }
        Err(e) => ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", e.to_string())
            .into_response(),
    }
}

/// br-36a3: a 401 for a token the credentials file holds as a role's counts toward the "role
/// tokens lost" incident; a random token does not.
async fn note_rejected_role(state: &AppState, token: String) {
    let project = state.project.clone();
    let role = tokio::task::spawn_blocking(move || {
        held_role(
            bridle_api::discovery::credentials_for_project(
                &bridle_api::discovery::credentials_path(),
                &project,
            ),
            &token,
        )
    })
    .await
    .ok()
    .flatten();
    let Some(role) = role else { return };
    if let Some(roles) = state
        .token_watch
        .role_rejected(&role, std::time::Instant::now())
    {
        let incidents = crate::orchestrator::RealIncidents {
            manager: state.manager.clone(),
            emitter: state.emitter.clone(),
        };
        crate::token_watch::raise(&incidents, &roles).await;
    }
}

/// The role the credentials file holds `token` for, if any (never the human's).
fn held_role(held: Vec<(String, String)>, token: &str) -> Option<String> {
    held.into_iter()
        .find(|(who, t)| who != "human" && t == token)
        .map(|(who, _)| who)
}

/// A named advisor's CLI adds its name (`BRIDLE_ADVISOR_NAME`) to the shared advisor token's
/// requests; it signs as `external:advisor/<name>` (`@machine` kept). A label, not proof.
fn named_advisor(mut principal: Principal, headers: &axum::http::HeaderMap) -> Principal {
    let rest = principal.id.strip_prefix(crate::sessions::ADVISOR);
    let name = headers
        .get(bridle_api::client::ADVISOR_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|n| valid_advisor_name(n));
    if let (Some(rest), Some(name)) = (rest, name)
        && (rest.is_empty() || rest.starts_with('@'))
    {
        principal.id = format!("{}/{name}{rest}", crate::sessions::ADVISOR);
    }
    principal
}

/// The project a request's sender listens on (br-rvqg); `None` when unknown.
#[derive(Debug, Clone)]
pub(crate) struct SenderProject(pub(crate) Option<String>);

/// Agents and the mail bridge are this daemon's own; the orchestrator is its machine's home
/// project, where there is one, whatever it says; anyone else is believed, as a label.
fn sender_project(
    state: &AppState,
    principal: &Principal,
    headers: &axum::http::HeaderMap,
) -> SenderProject {
    let claimed = || {
        headers
            .get(bridle_api::client::PROJECT_HEADER)
            .and_then(|v| v.to_str().ok())
            .filter(|p| bridle_api::address::valid_project(p))
            .map(str::to_string)
    };
    let local = !principal.id.contains('@');
    SenderProject(match principal.id.as_str() {
        _ if principal.kind == PrincipalKind::Agent && local => Some(state.project.clone()),
        // Only a home that exists: a machine with none would make every reply unroutable.
        crate::wake::ORCHESTRATOR => {
            let home = state.outbox.bridle_home();
            bridle_api::machines::machine_home(home)
                .home
                .filter(|p| bridle_api::address::Known::load(home).projects.contains(p))
                .or_else(claimed)
        }
        "external:mail" => claimed().or_else(|| Some(state.project.clone())),
        _ => claimed(),
    })
}

fn valid_advisor_name(n: &str) -> bool {
    !n.is_empty()
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Splits `external:advisor/<name>[@machine]` into the principal that owns the inbox
/// (`advisor[@machine]`) and the advisor's name.
fn split_named(external: &str) -> Option<(String, String)> {
    let (base, rest) = external.split_once('/')?;
    let (name, machine) = match rest.split_once('@') {
        Some((n, m)) => (n, Some(m)),
        None => (rest, None),
    };
    Some((
        match machine {
            Some(m) => format!("{base}@{m}"),
            None => base.to_string(),
        },
        name.to_string(),
    ))
}

/// An incident's owner is the orchestrator; the human may do anything it may
/// (incidents.md). Applies to promoting, resolving, dropping and reopening.
fn require_incident_owner(
    state: &AppState,
    principal: &Principal,
    id: &str,
) -> Result<(), ApiError> {
    let is_incident = state
        .tasks
        .get_task(id)
        .is_some_and(|t| t.kind == bridle_api::types::TicketKind::Incident);
    if is_incident
        && principal.kind != PrincipalKind::Human
        && principal.id != crate::wake::ORCHESTRATOR
    {
        return Err(ApiError::forbidden(
            "only the human or external:orchestrator may change an incident's state",
        ));
    }
    Ok(())
}

/// Marker line of a submitted task (line 1, or after the ticket path once accepted): `submitted by <principal>`.
const SUBMITTED_BY: &str = "submitted by ";

fn is_visitor(principal: &Principal) -> bool {
    principal.id.contains('@')
}

fn submitter_of(task: &Ticket) -> Option<&str> {
    // Accepting a task into a ticket prepends the ticket file path (and a blank line), so the
    // marker is no longer line 1. The submitter's own text always follows the marker, so the
    // first marker among the leading lines is the real one. No migration needed.
    task.body
        .lines()
        .take(4)
        .find_map(|l| l.strip_prefix(SUBMITTED_BY))
}

/// A visitor (`external:<name>@<machine>`) may only submit and comment on its own submission.
fn require_not_visitor(principal: &Principal) -> Result<(), ApiError> {
    if is_visitor(principal) {
        Err(ApiError::forbidden(
            "a visitor may only submit tasks and comment on its own submissions",
        ))
    } else {
        Ok(())
    }
}

/// An incident raised by the gateway, through the same helper the daemon uses for its own.
async fn incident_notice(
    state: State<AppState>,
    principal: Extension<Principal>,
    Json(req): Json<bridle_api::types::IncidentNotice>,
) -> Result<Json<serde_json::Value>, ApiError> {
    use crate::orchestrator::Incidents;
    require_human(&principal.0)?;
    let incidents = crate::orchestrator::RealIncidents {
        manager: state.manager.clone(),
        emitter: state.emitter.clone(),
    };
    incidents.record(&req.text).await;
    incidents.ask_orchestrator(&req.text).await;
    Ok(Json(serde_json::json!({})))
}

/// The store's `meta` key for the orchestrator hold (JSON; survives a daemon restart).
pub const HOLD_META_KEY: &str = "orchestrator_hold";

/// `POST /v1/orchestrator/hold` (human only): the supervisor stops relaunching until released.
async fn orchestrator_hold(
    State(state): State<AppState>,
    principal: Extension<Principal>,
    Json(req): Json<bridle_api::types::HoldOrchestratorRequest>,
) -> Result<Json<bridle_api::types::OrchestratorHold>, ApiError> {
    require_human(&principal.0)?;
    let hold = bridle_api::types::OrchestratorHold {
        reason: req.reason.filter(|r| !r.trim().is_empty()),
        since: chrono::Utc::now(),
    };
    let json = serde_json::to_string(&hold).expect("a plain struct serializes");
    state.store.swap_meta(HOLD_META_KEY, &json).await?;
    state.handover.set_hold(Some(hold.clone()));
    Ok(Json(hold))
}

/// `DELETE /v1/orchestrator/hold` (human only): supervision resumes at the next tick.
async fn orchestrator_release(
    State(state): State<AppState>,
    principal: Extension<Principal>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_human(&principal.0)?;
    state.store.swap_meta(HOLD_META_KEY, "").await?;
    let was = state.handover.set_hold(None);
    // The config key isn't ours to clear: say so, so `release` doesn't claim all is well.
    Ok(Json(serde_json::json!({
        "released": was.is_some(),
        "config_held": state.handover.config_held(),
    })))
}

fn require_human(principal: &Principal) -> Result<(), ApiError> {
    if principal.kind == PrincipalKind::Human {
        Ok(())
    } else {
        Err(ApiError::forbidden("this endpoint is human-only"))
    }
}

/// The queue is PM-owned; the human can override it, and every other
/// principal (the manager included) only reads it
/// (roles-and-lifecycle.md, "the queue"). Unlike [`require_not_worker`]'s
/// blocklist, this is an allowlist: `human`, an agent whose role is
/// `project-manager`, and exactly `external:orchestrator` (acting PM on a
/// small project with none; a visitor's `external:orchestrator@machine` is a
/// different principal and doesn't pass).
async fn require_pm_or_human(state: &AppState, principal: &Principal) -> Result<(), ApiError> {
    if principal.kind == PrincipalKind::Human {
        return Ok(());
    }
    if principal.id == crate::wake::ORCHESTRATOR {
        return Ok(());
    }
    let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
    let role = state.store.get_agent(name).await?.map(|a| a.role);
    if role.as_deref() == Some("project-manager") {
        Ok(())
    } else {
        Err(ApiError::forbidden(
            "only the project manager, the orchestrator or the human may edit the queue",
        ))
    }
}

/// Worker-like agents get no agent lifecycle authority
/// (docs/design/agent-host/roles-and-config.md): they can run arbitrary
/// Bash but must not spawn/interrupt/stop/resume/renew/remove agents via
/// the API. Worker-like means the role runs in a worktree (`workdir = "worktree"`), not that
/// it is named `worker`; a role missing from config counts too (fail closed: authority is
/// for the roles that are configured to manage). Manager, orchestrator, human and other
/// non-worktree principals pass through unchanged.
async fn require_not_worker(state: &AppState, principal: &Principal) -> Result<(), ApiError> {
    if principal.kind != PrincipalKind::Agent {
        return Ok(());
    }
    let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
    let role = state.store.get_agent(name).await?.map(|a| a.role);
    if role
        .as_deref()
        .is_some_and(|r| state.manager.role_is_worktree(r))
    {
        Err(ApiError::forbidden(
            "worker agents cannot use agent lifecycle endpoints",
        ))
    } else {
        Ok(())
    }
}

/// The shipped role names (workflow/base/roles/) and the short forms the daemon itself uses
/// (`pm-1`); configured roles are added on top, so a custom role's name is reserved too.
const RESERVED_BASES: [&str; 6] = [
    "advisor",
    "manager",
    "orchestrator",
    "product-manager",
    "worker",
    "pm",
];

/// The reserved base `name` falls under: equal to it, or `<base>-...`; case-insensitive (2vja).
fn reserved_base(role_names: &[String], name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    RESERVED_BASES
        .iter()
        .copied()
        .chain(role_names.iter().map(String::as_str))
        .find(|base| {
            let base = base.to_ascii_lowercase();
            name == base
                || name
                    .strip_prefix(base.as_str())
                    .is_some_and(|rest| rest.starts_with('-'))
        })
        .map(str::to_string)
}

/// Only the human, the daemon and the orchestrator create an agent under a reserved name;
/// agents (managers, PMs, workers) and other external principals don't. Resume and renew keep
/// an existing agent's name and don't come through here, so they are never blocked.
fn require_may_use_name(
    role_names: &[String],
    name: &str,
    principal: &Principal,
) -> Result<(), ApiError> {
    let Some(base) = reserved_base(role_names, name) else {
        return Ok(());
    };
    let allowed = matches!(principal.kind, PrincipalKind::Human | PrincipalKind::System)
        || principal.id == crate::wake::ORCHESTRATOR;
    if allowed {
        return Ok(());
    }
    let role = if base == "pm" {
        "product-manager"
    } else {
        &base
    };
    Err(ApiError::forbidden(format!(
        "name {name} is reserved for the {role} role; spawn it as {role} (only the human, the orchestrator or the daemon may create it)"
    )))
}

// ---------- orchestrator handover notes ----------

/// Any principal may write; the note is keyed by the writer's own identity (never the body).
async fn write_handover(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<WriteHandoverRequest>,
) -> Result<Json<Handover>, ApiError> {
    if req.body.trim().is_empty() {
        return Err(ApiError::bad_request("the note is empty"));
    }
    let h = state
        .store
        .insert_handover(
            &handover_role(&principal),
            &state.project,
            &req.body,
            &principal.id,
        )
        .await?;
    state.tasks.enqueue_handover(&h)?;
    if principal.id.starts_with("external:") {
        state
            .store
            .close_handover_requests(&format!("external:{}", h.role))
            .await?;
    }
    Ok(Json(h))
}

/// The key of a principal's notes: its id without `external:` and without `@machine`, so
/// `aide`, `advisor/doc-review`, `agent:manager-2`. The human writes the orchestrator's.
fn handover_role(principal: &Principal) -> String {
    if principal.kind == PrincipalKind::Human {
        return "orchestrator".to_string();
    }
    let id = principal
        .id
        .strip_prefix("external:")
        .unwrap_or(&principal.id);
    id.split('@').next().unwrap_or(id).to_string()
}

#[derive(serde::Deserialize)]
struct HandoverFilter {
    role: Option<String>,
}

async fn list_handovers(
    State(state): State<AppState>,
    Query(f): Query<HandoverFilter>,
) -> Result<Json<Vec<Handover>>, ApiError> {
    let mut list = state.store.list_handovers().await?;
    if let Some(role) = f.role {
        list.retain(|h| h.role == role);
    }
    Ok(Json(list))
}

async fn latest_handover(
    State(state): State<AppState>,
    Query(f): Query<HandoverFilter>,
) -> Result<Json<Option<Handover>>, ApiError> {
    let mut list = state.store.list_handovers().await?;
    if let Some(role) = f.role {
        list.retain(|h| h.role == role);
    }
    Ok(Json(list.into_iter().next()))
}

async fn get_handover(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Handover>, ApiError> {
    state
        .store
        .get_handover(&id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("no handover {id}")))
}

// ---------- orchestrator wake ----------

/// The long poll behind `bridle wait-for-wake` (orchestrator-supervision.md, section 5).
async fn orchestrator_wake(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<bridle_api::types::OrchestratorWakeQuery>,
) -> Result<Json<WakeResponse>, ApiError> {
    if principal.id != crate::wake::ORCHESTRATOR {
        return Err(ApiError::forbidden(
            "only external:orchestrator may wait for wakes",
        ));
    }
    let wakes = orchestrator_wakes(&state, &principal.id, q.timeout_secs).await;
    Ok(Json(WakeResponse { wakes }))
}

/// The orchestrator's wait, shared by `GET /v1/orchestrator/wake` and `GET /v1/wake` for
/// `external:orchestrator`: queued wakes at once, else the next one, empty at the timeout.
async fn orchestrator_wakes(
    state: &AppState,
    reader: &str,
    timeout_secs: Option<u64>,
) -> Vec<bridle_api::types::WakeReason> {
    // Held while the request is open; a client that hangs up drops this future and the guard.
    let _waiting = state.waiters.opened();
    // Noted at both ends so forwarders on this machine find the waiter (br-dg5g).
    crate::wake::note_orchestrator_waiter(state.outbox.bridle_home(), &state.project);
    let timeout = crate::wake::clamp_timeout(timeout_secs, crate::wake::POLL_TIMEOUT);
    let wakes = tokio::select! {
        w = state.wakes.wait(timeout) => w,
        reason = state.waiters.stopping() => vec![bridle_api::types::WakeReason {
            reason: bridle_api::types::DAEMON_STOPPING_WAKE.to_string(),
            text: reason,
            detail: serde_json::Value::Null,
        }],
    };
    // Closing clears the note (unless another wait is still open here) so mail stops going to a
    // daemon whose waiter exited; the grace-period re-wait notes it again (br-u974).
    if state.waiters.open_count() <= 1 {
        crate::wake::clear_orchestrator_waiter(state.outbox.bridle_home(), &state.project);
    }
    if !wakes.is_empty() {
        state.waiters.delivered(chrono::Utc::now());
    }
    // The wakes were taken off the queue above, so each is answered here exactly once; their
    // messages (in `detail`, text included) are read now that they're being returned.
    for w in wakes.iter().filter(|w| w.reason == "message") {
        if let Some(id) = w.detail["id"].as_str() {
            mark_read_by(
                state,
                id,
                reader,
                serde_json::json!({"channel": bridle_api::types::channel::WAITER}),
            )
            .await;
        }
    }
    wakes
}

/// The long poll behind `bridle agent wake <identifier>`: the daemon decides when
/// `crate::principal_wake::wake_reasons` has something for that principal.
async fn principal_wake(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<bridle_api::types::PrincipalWakeQuery>,
) -> Result<Json<bridle_api::types::PrincipalWakeResponse>, ApiError> {
    let target = wake_target(&state, &principal, &q.principal).await?;
    // The orchestrator's wakes are taken off a shared queue: only it may drain them.
    if target == crate::wake::ORCHESTRATOR && principal.id != crate::wake::ORCHESTRATOR {
        return Err(ApiError::forbidden(
            "only external:orchestrator may wait for its wakes",
        ));
    }
    let timeout = crate::wake::clamp_timeout(q.timeout_secs, crate::wake::MAX_WAKE_TIMEOUT);
    // Messages handed to a non-human stay unread until its session's next wake or inbox
    // acknowledges them (9aj2); the human's reads are explicit.
    let take = principal.kind != PrincipalKind::Human;
    let orchestrator = target == crate::wake::ORCHESTRATOR;
    if take && !orchestrator {
        // This call is the acknowledgement of what this session's last wait printed.
        for id in state.waiters.take_unacked(&target, q.session.as_deref()) {
            let unread = matches!(
                state.store.get_message(&id).await?,
                Some(m) if !matches!(m.state, MessageState::Read | MessageState::Dropped)
            );
            if unread {
                mark_read_by(
                    &state,
                    &id,
                    &principal.id,
                    serde_json::json!({
                        "channel": bridle_api::types::channel::WAITER,
                        "acknowledged": true,
                        "session": q.session,
                    }),
                )
                .await;
            }
        }
    }
    let (_waiting, ended) = state
        .waiters
        .principal_opened(&target, q.session.as_deref());
    // The orchestrator's wakes are daemon-decided facts queued in `Wakes`, not just unread
    // messages; they come back as reasons carrying the same text and detail as before.
    let reasons = tokio::select! {
        biased;
        _ = ended => vec![bridle_api::types::PrincipalWakeReason {
            reason: bridle_api::types::WAIT_SUPERSEDED_WAKE.to_string(),
            ..Default::default()
        }],
        w = orchestrator_wakes(&state, &target, q.timeout_secs), if orchestrator => w
            .into_iter()
            .map(|w| bridle_api::types::PrincipalWakeReason {
                reason: w.reason,
                text: Some(w.text),
                detail: Some(w.detail),
                ..Default::default()
            })
            .collect(),
        r = crate::principal_wake::wait(
            &state.store,
            &state.waiters,
            &state.emitter,
            &state.project,
            &target,
            timeout,
            take,
        ), if !orchestrator => r?,
        reason = state.waiters.stopping() => vec![bridle_api::types::PrincipalWakeReason {
            reason: bridle_api::types::DAEMON_STOPPING_WAKE.to_string(),
            text: Some(reason),
            detail: state.waiters.stop_detail(),
            ..Default::default()
        }],
    };
    if !orchestrator && !reasons.is_empty() {
        state.waiters.delivered(chrono::Utc::now());
    }
    // Handed over, not read: remember them for the session's next call and say so in the log.
    if take && !orchestrator {
        let ids: Vec<String> = reasons
            .iter()
            .flat_map(|r| &r.messages)
            .map(|m| m.id.clone())
            .collect();
        state
            .waiters
            .handed_over(&target, q.session.as_deref(), &ids);
        for id in &ids {
            let _ = state
                .emitter
                .emit(
                    bridle_api::types::event_kind::MESSAGE_DELIVERED,
                    principal.id.clone(),
                    None,
                    read_data(
                        id,
                        serde_json::json!({
                            "channel": bridle_api::types::channel::WAITER,
                            "pid": q.pid,
                            "session": q.session,
                        }),
                    ),
                )
                .await;
        }
    }
    Ok(Json(bridle_api::types::PrincipalWakeResponse { reasons }))
}

/// Resolves `principal` and checks the caller may wait for (or stop waits of) it.
async fn wake_target(
    state: &AppState,
    principal: &Principal,
    wanted: &str,
) -> Result<String, ApiError> {
    let target = resolve_to(&state.store, principal, Some(wanted))
        .await?
        .unwrap_or_default();
    let mine = resolve_to(&state.store, principal, Some("me")).await?;
    let owner = split_named(&target).map(|(o, _)| o);
    // A named advisor session shares its owner's token, so the owner may wait for it too.
    let allowed = match principal.kind {
        PrincipalKind::Human => true,
        PrincipalKind::Local => false,
        _ => mine.as_deref() == Some(target.as_str()) || owner.as_deref() == mine.as_deref(),
    };
    if !allowed {
        return Err(ApiError::forbidden(
            "a principal may only wait for its own wake (or the human for any)",
        ));
    }
    Ok(target)
}

async fn wake_status(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<bridle_api::types::WakeStatusQuery>,
) -> Result<Json<bridle_api::types::WakeStatusResponse>, ApiError> {
    // The orchestrator may run `session stop`, which asks whether the session can hear it.
    let target = if principal.id == "external:orchestrator" {
        resolve_to(&state.store, &principal, Some(&q.principal))
            .await?
            .unwrap_or_default()
    } else {
        wake_target(&state, &principal, &q.principal).await?
    };
    let (waiting, stopped) = state.waiters.wait_status(&target, q.session.as_deref());
    Ok(Json(bridle_api::types::WakeStatusResponse {
        waiting,
        stopped,
    }))
}

// ---------- mail with no waiter (br-sz22) ----------

/// An interactive session's address: it hears mail only while it keeps a waiter open.
fn is_session_address(to: &str) -> bool {
    to.strip_prefix("external:").is_some_and(|name| {
        let base = name.split(['/', '@']).next().unwrap_or(name);
        matches!(base, "aide" | "advisor" | "orchestrator")
    })
}

fn no_waiter_note(to: &str, project: &str) -> String {
    let to = bridle_api::address::display(to, Some(project));
    format!("no waiter open for {to}: not read yet")
}

fn add_note(msg: &mut Message, note: String) {
    msg.recipient_note = Some(match msg.recipient_note.take() {
        Some(old) => format!("{old}; {note}"),
        None => note,
    });
}

/// Whether nothing is waiting for mail to `to`, counting everyone who shares its inbox.
async fn no_waiter_for(state: &AppState, to: &str) -> Result<bool, ApiError> {
    let inbox = crate::principal_wake::shared_inbox(&state.store, &state.project, to).await?;
    Ok(!inbox.iter().any(|a| state.waiters.is_waiting(a)))
}

/// Whether mail from `from` to `target` would reach a session address with no waiter open.
/// Ask before sending: the message wakes an open waiter, which then closes (br-c9sw).
async fn is_unwaited(state: &AppState, from: &str, target: &ToTarget) -> Result<bool, ApiError> {
    let ToTarget::External(to) = target else {
        return Ok(false);
    };
    Ok(!from.starts_with("system")
        && from != to
        && is_session_address(to)
        && no_waiter_for(state, to).await?)
}

/// One round of the stall watch (br-446k): diagnose, then alert the human and tell senders.
pub(crate) async fn watch_stalls(state: &AppState) {
    if let Err(e) = stall_round(state).await {
        tracing::warn!(error = e.message, "stall watch failed");
    }
}

async fn stall_round(state: &AppState) -> Result<(), ApiError> {
    let now = Utc::now();
    let mail = state
        .store
        .list_messages(ListMessages {
            to: None,
            from: None,
            unread: true,
            limit: None,
        })
        .await?;
    let seen = stall_sources(state, &mail).await?;
    let minutes = |d: std::time::Duration| chrono::Duration::from_std(d).unwrap_or_default();
    let limits = stalls::Limits {
        prompt: chrono::Duration::minutes(3),
        no_waiter: minutes(state.waiter_grace),
        unread: minutes(state.unread_note_after),
        unread_working: chrono::Duration::minutes(15),
    };
    let tz = state
        .schedule_timezone
        .parse()
        .unwrap_or(chrono_tz::America::New_York);
    let (actions, memory) = {
        let mut watch = state.stalls.lock().expect("stall watch lock");
        let actions = watch.tick(now, &seen, &mail, &limits, &state.project, tz);
        (actions, serde_json::to_string(&*watch).unwrap_or_default())
    };
    state.store.swap_meta(stalls::META_KEY, &memory).await?;
    let incidents = RealIncidents {
        manager: state.manager.clone(),
        emitter: state.emitter.clone(),
    };
    for action in actions {
        match action {
            stalls::Action::Alert(text) => incidents.alarm(&text).await,
            stalls::Action::Note {
                from,
                to,
                id,
                more,
                minutes,
                reason,
            } => {
                let body = unread_note(state, &to, &id, more, minutes, reason).await?;
                if let Err(e) = send_stall_note(state, &id, &from, body).await {
                    tracing::warn!(message = %id, error = e.message, "unread note not sent");
                }
            }
        }
    }
    Ok(())
}

/// What a sender is told of its unread message. `reason` is `None` when no session of the
/// recipient is listening here.
async fn unread_note(
    state: &AppState,
    to: &str,
    id: &str,
    more: usize,
    minutes: i64,
    reason: Option<String>,
) -> Result<String, ApiError> {
    let msg = state.store.get_message(id).await?;
    let elsewhere = msg
        .as_ref()
        .and_then(|m| m.from_project.as_deref())
        .is_some_and(|p| p != state.project);
    // A forwarded sender knows the message by its own outbox id; one that posted here straight
    // from another project needs to be told whose number it is.
    let id = match state.store.forwarded_origin_id(id).await? {
        Some(theirs) => theirs,
        None if elsewhere => format!("{id}@{}", state.project),
        None => id.to_string(),
    };
    let more = match more {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let address = bridle_api::address::display(to, Some(&state.project));
    if let Some(reason) = reason {
        return Ok(format!(
            "{address} has not read {id}{more} ({minutes} min): {reason}. No need to resend."
        ));
    }
    let name = bridle_api::address::display(to, None);
    let full = msg.map(|m| m.to).unwrap_or_default();
    let known = state.store.projects_of_sender(&full).await?;
    let next = not_listening(&name, &state.project, known);
    Ok(format!("{next} ({id}{more} unread, {minutes} min)."))
}

/// The unread note's opening when no session of `name` listens on `project`. `known` are the
/// projects it has written from: naming them for a per-project role would send one project's
/// business to another's session (br-d723).
fn not_listening(name: &str, project: &str, known: Vec<String>) -> String {
    if crate::address::is_per_project(name) {
        return format!("no {name} is listening on {project}; the mail waits in its inbox there");
    }
    let list: Vec<String> = known
        .into_iter()
        .filter(|p| p != project)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|p| format!("{name}@{p}"))
        .collect();
    let next = if list.is_empty() {
        format!("if it listens elsewhere, send to {name}@<project>, or tell the human if you can't")
    } else {
        format!(
            "it has written from elsewhere: send to {}",
            list.join(" or ")
        )
    };
    format!("no {name} is listening on {project}; {next}")
}

/// Every recipient the watch looks at: the diagnosis of each live agent and session, and a
/// stand-in for each session address with unread mail and no session here.
async fn stall_sources(state: &AppState, mail: &[Message]) -> Result<Vec<stalls::Seen>, ApiError> {
    let reports = crate::diagnose::reports(state, None).await?;
    let ids: std::collections::HashMap<String, String> = state
        .store
        .list_agents(false)
        .await?
        .into_iter()
        .map(|a| (a.name, a.id))
        .collect();
    let is_home = bridle_api::machines::machine_home(&state.bridle_home).is_home(&state.project);
    // A hold or recovery mode is the human saying to leave the orchestrator alone.
    let orchestrator_left_alone = state.handover.command_hold().is_some()
        || state
            .bridle_home
            .join(crate::orchestrator::RECOVERY_FILE)
            .exists();
    let mut seen = Vec::new();
    for r in reports {
        let (target, session) = match r.kind.as_str() {
            "agent" => match ids.get(&r.name) {
                Some(id) => (id.clone(), false),
                None => continue,
            },
            // Every daemon reads the machine's pid file: only the home one speaks for it.
            "orchestrator" if !is_home => continue,
            _ => (format!("external:{}", r.name), true),
        };
        seen.push(stalls::Seen {
            on_purpose: r.kind == "orchestrator" && orchestrator_left_alone,
            no_listener: r.listener.as_deref() == Some(crate::diagnose::NO_LISTENER),
            target,
            name: r.name,
            session,
            verdict: r.verdict,
            why: r.why,
            notes: r.notes,
        });
    }
    // Right after a start no waiter has reconnected yet.
    let settle = chrono::Duration::from_std(state.unread_note_after).unwrap_or_default();
    if Utc::now() - state.started_at < settle.min(crate::diagnose::DAEMON_YOUNG) {
        return Ok(seen);
    }
    for m in mail {
        if !is_session_address(&m.to) || seen.iter().any(|s| s.target == m.to) {
            continue;
        }
        let waiting = state.waiters.is_waiting(&m.to);
        let name = m.to.trim_start_matches("external:").to_string();
        seen.push(stalls::Seen {
            target: m.to.clone(),
            on_purpose: state.waiters.wait_status(&m.to, None).1,
            name,
            session: false,
            verdict: if waiting {
                Verdict::Listening
            } else {
                Verdict::NotRunning
            },
            why: None,
            no_listener: !waiting,
            notes: Vec::new(),
        });
    }
    Ok(seen)
}

/// Tells `from`, on the project it listens on, about its message `id` held here.
async fn send_stall_note(
    state: &AppState,
    id: &str,
    from: &str,
    body: String,
) -> Result<(), ApiError> {
    let sender_project = state
        .store
        .get_message(id)
        .await?
        .and_then(|m| m.from_project);
    if let Some(project) = sender_project
        && project != state.project
        && state.outbox.check_destination(&project).is_ok()
    {
        let to = bridle_api::address::split(from).map_or(from, |(name, _)| name);
        let system = format!("system@{}", state.outbox.machine_name());
        let note = (MessageKind::Note, body.as_str(), When::Now, None);
        let here = Some(state.project.clone());
        enqueue_to_home(state, &project, &system, to, here, note).await?;
        return Ok(());
    }
    for target in resolve_targets(state, from).await? {
        let req = (&MessageKind::Note, body.as_str(), When::Now, &None);
        if forward_to_home(state, "system", &None, &target, req)
            .await?
            .is_none()
        {
            state
                .manager
                .send(
                    "system".to_string(),
                    target,
                    MessageKind::Note,
                    body.clone(),
                    When::Now,
                    None,
                )
                .await?;
        }
    }
    Ok(())
}

/// `bridle agent wake --stop`: ends this session's open wait, or those of one identity.
async fn stop_wake(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<bridle_api::types::StopWakeRequest>,
) -> Result<Json<bridle_api::types::StopWakeResponse>, ApiError> {
    let stopped = match (&req.principal, &req.session) {
        (Some(p), _) => {
            let target = wake_target(&state, &principal, p).await?;
            state.waiters.end_principal_waits(&target, None)
        }
        (None, Some(s)) => state.waiters.end_principal_waits("", Some(s)),
        (None, None) => {
            return Err(ApiError::bad_request(
                "no session to stop a wait for (not started by bridle session); name an identity",
            ));
        }
    };
    Ok(Json(bridle_api::types::StopWakeResponse { stopped }))
}

async fn register_session(
    State(state): State<AppState>,
    Json(req): Json<bridle_api::types::SessionRegister>,
) -> Json<bridle_api::types::SessionInfo> {
    let identity = req.identity.clone();
    let info = state.sessions.register(req, chrono::Utc::now());
    state.sessions.recover_stranded(&identity).await;
    Json(info)
}

async fn end_session(
    State(state): State<AppState>,
    Json(req): Json<bridle_api::types::SessionEnd>,
) -> Json<serde_json::Value> {
    state.sessions.end(req).await;
    Json(serde_json::json!({}))
}

async fn keep_session(
    State(state): State<AppState>,
    Json(req): Json<bridle_api::types::SessionKeep>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .sessions
        .keep(&req.identity)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(serde_json::json!({})))
}

/// `bridle review now`: the document's pending threads go to its agent without waiting out the
/// quiet period.
async fn review_now(
    State(state): State<AppState>,
    Json(req): Json<bridle_api::types::ReviewNowRequest>,
) -> Result<Json<bridle_api::types::ReviewNowResponse>, ApiError> {
    let r = state
        .doc_watch
        .review_now(&req.path, req.resend)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(bridle_api::types::ReviewNowResponse {
        path: req.path,
        agent: r.agent,
        threads: r.threads,
    }))
}

/// `bridle review add`, for the gateway: a UI comment puts its document under review.
async fn review_add(
    State(state): State<AppState>,
    Json(req): Json<bridle_api::types::ReviewAddRequest>,
) -> Result<Json<bridle_api::types::ReviewAddResponse>, ApiError> {
    let under_review = state
        .doc_watch
        .add(&req.path, req.only_if_pending)
        .map_err(ApiError::bad_request)?;
    Ok(Json(bridle_api::types::ReviewAddResponse {
        path: req.path,
        under_review,
    }))
}

// ---------- documents (br-5e4k) ----------
//
// The human token reads and edits this daemon's own repo's documents (the gateway's document
// view, served by the daemon itself so a remote gateway can reach it). The rules live in
// `bridle-docs`; here only the principal check, the blocking hop and the error mapping.

impl From<bridle_docs::documents::DocError> for ApiError {
    fn from(e: bridle_docs::documents::DocError) -> Self {
        use bridle_docs::documents::DocError;
        let (status, code) = match &e {
            DocError::UnknownProject(_) | DocError::NotFound(_) => {
                (StatusCode::NOT_FOUND, "not_found")
            }
            DocError::BadPath(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            DocError::NotText(_) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"),
            DocError::Stale => (StatusCode::CONFLICT, "conflict"),
            DocError::DetachedHead => (StatusCode::FORBIDDEN, "forbidden"),
            DocError::NotAvailable(_) => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
            DocError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        ApiError::new(status, code, e.to_string())
    }
}

async fn in_repo<T: Send + 'static>(
    state: &AppState,
    f: impl FnOnce(&std::path::Path) -> Result<T, bridle_docs::documents::DocError> + Send + 'static,
) -> Result<T, ApiError> {
    let repo = std::path::PathBuf::from(&state.repo);
    tokio::task::spawn_blocking(move || f(&repo))
        .await
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", e.to_string()))?
        .map_err(ApiError::from)
}

/// `GET /v1/documents?q=`.
async fn search_documents_route(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(query): Query<bridle_docs::documents::SearchQuery>,
) -> Result<Json<bridle_docs::documents::DocumentMatches>, ApiError> {
    require_human(&principal)?;
    let paths = in_repo(&state, move |repo| {
        Ok(bridle_docs::documents::search_documents(repo, &query.q))
    })
    .await?;
    Ok(Json(bridle_docs::documents::DocumentMatches {
        project: state.project.clone(),
        paths,
    }))
}

/// `GET /v1/documents/{*path}`.
async fn read_document_route(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(path): Path<String>,
) -> Result<Json<bridle_docs::documents::Document>, ApiError> {
    require_human(&principal)?;
    let project = state.project.clone();
    let doc = in_repo(&state, move |repo| {
        bridle_docs::documents::read_document(repo, &project, &path)
    })
    .await?;
    Ok(Json(doc))
}

/// `PUT /v1/documents/{*path}`: the guarded write, committed on the checked-out branch.
async fn write_document_route(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(path): Path<String>,
    Json(req): Json<bridle_docs::documents::DocumentWrite>,
) -> Result<Json<bridle_docs::documents::DocumentSaved>, ApiError> {
    require_human(&principal)?;
    let (project, rel) = (state.project.clone(), path.clone());
    let saved = in_repo(&state, move |repo| {
        bridle_docs::documents::write_document(repo, &project, &rel, &req)
    })
    .await?;
    // A comment saved from the UI puts the document under review (jrm2); the save is already
    // committed, so a failure here is logged, not an error.
    if let Err(e) = state.doc_watch.add(&path, true) {
        tracing::warn!("not added to review: {path}: {e}");
    }
    Ok(Json(saved))
}

/// `POST /v1/links/resolve`.
async fn resolve_links_route(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<bridle_docs::documents::LinkResolveRequest>,
) -> Result<Json<bridle_docs::documents::ResolvedLinks>, ApiError> {
    require_human(&principal)?;
    let links = in_repo(&state, move |repo| {
        Ok(bridle_docs::documents::resolve_links(repo, &req.targets))
    })
    .await?;
    Ok(Json(bridle_docs::documents::ResolvedLinks {
        project: state.project.clone(),
        links,
    }))
}

/// `GET /v1/specs`.
async fn specs_route(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<bridle_docs::specs::ProjectSpecs>, ApiError> {
    require_human(&principal)?;
    let specs = in_repo(&state, |repo| Ok(bridle_docs::specs::load(repo))).await?;
    Ok(Json(bridle_docs::specs::ProjectSpecs {
        project: state.project.clone(),
        specs,
    }))
}

async fn list_sessions(State(state): State<AppState>) -> Json<Vec<bridle_api::types::SessionInfo>> {
    Json(state.sessions.list())
}

/// `bridle handover done`: only the marker (slice 3 stores the note). The supervisor stops and
/// relaunches the session on its next tick.
async fn orchestrator_handover(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<bridle_api::types::HandoverDone>, ApiError> {
    if principal.kind != PrincipalKind::Human && principal.id != crate::wake::ORCHESTRATOR {
        return Err(ApiError::forbidden(
            "only the human and external:orchestrator may mark a handover done",
        ));
    }
    let marked_at = chrono::Utc::now();
    state.handover.mark(marked_at);
    Ok(Json(bridle_api::types::HandoverDone { marked_at }))
}

// ---------- health / status ----------

async fn health(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    let agent_count = state.store.list_agents(false).await?.len() as u32;
    Ok(Json(Health {
        ok: true,
        version: state.version.clone(),
        agent_count,
        started_at: Some(state.started_at),
    }))
}

fn stopped_by_daemon_shutdown(agent: &bridle_api::types::Agent) -> bool {
    agent
        .exit
        .as_ref()
        .is_some_and(|e| e.reason == crate::supervisor::DAEMON_SHUTDOWN_REASON)
}

async fn status(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<Status>, ApiError> {
    let agents_by_state = state.store.agents_by_state().await?;
    let unread = state.store.unread_count("human").await?;
    let rate_limits = state.store.rate_limits().await?;
    let claude_version = state.store.get_meta("claude_version").await?;
    let mut merged_leftovers = Vec::new();
    for agent in state.store.list_agents(true).await? {
        if agent.state == bridle_api::types::AgentState::Stopped
            // Stopped by a daemon shutdown: due a resume, not a removal.
            && !stopped_by_daemon_shutdown(&agent)
            && let Some(branch) = &agent.branch
            && matches!(
                crate::worktree::is_merged(&state.workspace.repo, branch).await,
                Ok(true)
            )
        {
            merged_leftovers.push(agent.name);
        }
    }
    let (waiter_open, last_wake_at) = state.waiters.snapshot();
    let draining = state.manager.draining();
    let draining_on: Vec<String> = if draining {
        let busy = state
            .store
            .list_agents(false)
            .await?
            .into_iter()
            .filter(|a| a.state.is_running() && a.state != bridle_api::types::AgentState::Idle)
            .collect::<Vec<_>>();
        drain_holder_labels(
            &busy,
            &state.manager.spawn_holders(),
            &state.lands.holding_for(state.lands.cap()),
            state.manager.postponed_until(),
            pid_alive,
        )
    } else {
        Vec::new()
    };
    let stall_incidents = state.stalls.lock().expect("stall watch lock").incidents();
    let visitor_home = state.store.visitor_home(&principal.id.to_string()).await?;
    let home = state.bridle_home.clone();
    let ui = tokio::task::spawn_blocking(move || {
        bridle_api::ui_version::read(&bridle_api::ui_version::ui_dir(&home), &home)
    })
    .await
    .ok();
    Ok(Json(Status {
        ui,
        daemon: bridle_api::types::DaemonInfo {
            project: state.project.clone(),
            workspace: state.workspace.workspace.to_string_lossy().into_owned(),
            repo: state.repo.clone(),
            url: state.url.clone(),
            pid: state.pid,
            started_at: state.started_at,
            task_prefix: Some(state.tasks.prefix().to_string()),
            version: state.version.clone(),
        },
        principal: principal.id,
        visitor_home,
        agents_by_state,
        unread_human_messages: unread,
        rate_limits,
        claude_version,
        budget_state: state.governor.snapshot().default.state,
        ci: state.ci.last(),
        ci_github: Some(state.ci.enabled()),
        merged_leftovers,
        state_push: state.tasks.state_push_status(),
        load: state.manager.load_status(),
        incidents: state
            .tasks
            .active_incidents()
            .into_iter()
            .chain(stall_incidents)
            .collect(),
        pending_tasks: state
            .tasks
            .list_tasks()
            .into_iter()
            .filter(|t| t.state == bridle_api::types::TicketState::Pending)
            .map(|t| bridle_api::types::PendingTicket {
                id: t.id,
                title: t.title,
                created_by: t.created_by,
            })
            .collect(),
        orchestrator_hold: state.handover.hold(),
        waiter_open,
        last_wake_at,
        upgrade_waiting: state.manager.upgrade_waiting(),
        draining,
        draining_on,
        postponed_until: state.manager.postponed_until(),
        held: state.manager.held(),
        sessions: state.sessions.list(),
        outbox: state.store.outbox_peers().await?,
    }))
}

async fn agent_status(
    State(state): State<AppState>,
    Query(q): Query<bridle_api::types::AgentStatusQuery>,
) -> Result<Json<bridle_api::types::AgentStatusList>, ApiError> {
    let reports = crate::diagnose::reports(&state, q.name.as_deref()).await?;
    if let Some(name) = &q.name
        && reports.is_empty()
    {
        return Err(ApiError::not_found(format!(
            "no agent or session {name:?} (see `bridle agent status`)"
        )));
    }
    Ok(Json(bridle_api::types::AgentStatusList { reports }))
}

// ---------- budget ----------

async fn budget(State(state): State<AppState>) -> Result<Json<BudgetStatus>, ApiError> {
    let snapshot = state.governor.snapshot();
    let cfg = state.governor.config();
    let rate_limits = state.store.rate_limits().await?;
    let staleness = state.governor.effective_staleness(&rate_limits);
    let mut windows = Vec::new();
    for window in [
        "five_hour",
        "seven_day",
        "seven_day_opus",
        "seven_day_sonnet",
    ] {
        let rl = rate_limits.iter().find(|r| r.window == window);
        let block = if window == "seven_day_opus" {
            snapshot.per_model.get("opus").cloned().unwrap_or_default()
        } else if window == "seven_day_sonnet" {
            snapshot
                .per_model
                .get("sonnet")
                .cloned()
                .unwrap_or_default()
        } else if snapshot.default.window.as_deref() == Some(window) {
            snapshot.default.clone()
        } else {
            crate::governor::WindowBlock::default()
        };
        let age = rl.map(|r| (Utc::now() - r.observed_at).to_std().unwrap_or_default());
        windows.push(WindowStatus {
            window: window.to_string(),
            state: block.state,
            status: rl.and_then(|r| r.status.clone()),
            utilization: rl.and_then(|r| r.utilization),
            resets_at: rl.and_then(|r| r.resets_at),
            observed_at: rl.map(|r| r.observed_at),
            stale: age.is_none_or(|a| a > staleness),
            age_secs: age.map(|a| a.as_secs()),
        });
    }
    let five_hour = state.governor.applied_five_hour();
    let mut thresholds = cfg.to_wire();
    thresholds
        .hold_at
        .insert("five_hour".into(), five_hour.hold_at);
    thresholds
        .wind_down_at
        .insert("five_hour".into(), five_hour.wind_down_at);
    thresholds
        .stop_at
        .insert("five_hour".into(), five_hour.stop_at);
    let reasons = budget_reasons(&windows, &thresholds);
    let schedule_override = state
        .governor
        .schedule_override_status()
        .map(|(period, until)| ScheduleOverrideStatus { period, until });
    Ok(Json(BudgetStatus {
        state: snapshot.default.state,
        windows,
        thresholds,
        next_change: five_hour.next_change.clone(),
        five_hour,
        schedule: state.governor.schedule_info(),
        reasons,
        human_hold: state
            .governor
            .hold_status()
            .map(|until| HoldStatus { until }),
        schedule_override: schedule_override.clone(),
        max_workers_override: state.manager.max_workers_override(),
        override_: schedule_override,
    }))
}

/// One line per window above `normal`: the threshold it crossed or the
/// `status` reported with it (`allowed_warning` is shown but forces nothing,
/// ticket kv7d).
fn budget_reasons(
    windows: &[WindowStatus],
    t: &bridle_api::types::BudgetThresholds,
) -> Vec<String> {
    let mut out = Vec::new();
    for w in windows {
        if w.state == bridle_api::types::GovernorState::Normal {
            continue;
        }
        let pct = w.utilization.map(|u| u * 100.0);
        let get = |m: &std::collections::BTreeMap<String, f64>| {
            m.get(&w.window).or_else(|| m.get("default")).copied()
        };
        let crossed = pct.and_then(|p| {
            [
                ("stop_at", get(&t.stop_at)),
                ("wind_down_at", get(&t.wind_down_at)),
                ("hold_at", get(&t.hold_at)),
            ]
            .into_iter()
            .find(|(_, v)| v.is_some_and(|v| p >= v))
        });
        let status = w.status.as_deref().filter(|s| *s != "allowed");
        let mut line = format!("{} is {}", w.window, w.state);
        if let (Some((name, Some(v))), Some(p)) = (crossed, pct) {
            line.push_str(&format!(": {p:.0}% >= {name} {v:.0}%"));
        }
        if let Some(s) = status {
            line.push_str(&format!("; status {s}"));
        }
        out.push(line);
    }
    out
}

async fn budget_hold(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<BudgetHoldRequest>,
) -> Result<Json<BudgetStatus>, ApiError> {
    require_human(&principal)?;
    state.governor.hold(req.until);
    state.governor.recompute().await;
    budget(State(state)).await
}

async fn budget_release(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<BudgetStatus>, ApiError> {
    require_human(&principal)?;
    state.governor.release();
    state.governor.recompute().await;
    budget(State(state)).await
}

async fn budget_override(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<BudgetOverrideRequest>,
) -> Result<Json<BudgetStatus>, ApiError> {
    require_human(&principal)?;
    state.governor.set_schedule_override(req.period, req.until);
    state.governor.recompute().await;
    budget(State(state)).await
}

async fn budget_override_clear(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<BudgetStatus>, ApiError> {
    require_human(&principal)?;
    state.governor.clear_schedule_override();
    state.governor.recompute().await;
    budget(State(state)).await
}

async fn budget_max_workers(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<MaxWorkersRequest>,
) -> Result<Json<BudgetStatus>, ApiError> {
    require_human(&principal)?;
    state.governor.forget_preset_cap();
    state.manager.set_max_workers_override(req.max_workers);
    budget(State(state)).await
}

// ---------- agents ----------

async fn list_agents(State(state): State<AppState>) -> Result<Json<Vec<Agent>>, ApiError> {
    Ok(Json(state.store.list_agents(true).await?))
}

async fn spawn_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<SpawnRequest>,
) -> Result<Json<Agent>, ApiError> {
    require_not_worker(&state, &principal).await?;
    if let Some(ticket) = &req.ticket
        && principal.id != "human"
    {
        state.tasks.require_settled(ticket)?;
        // A worker is for a planned, queued ticket (br-h6h8); a re-spawn for a claimed one is fine.
        if req.role == "worker"
            && let Some(task) = state.tasks.get_task(ticket)
            && !matches!(
                task.state,
                bridle_api::types::TicketState::Planned | bridle_api::types::TicketState::Claimed
            )
        {
            return Err(TicketError::Conflict(format!(
                "ticket {ticket} is {:?}, not planned: plan and queue it before spawning a worker",
                task.state
            ))
            .into());
        }
    }
    if let Some(name) = &req.name {
        require_may_use_name(&state.manager.role_names(), name, &principal)?;
    }
    let mut req = req;
    req.components = if req.components.is_empty() {
        // Default to the spawner's claimed task's scope (components.md).
        state
            .tasks
            .list_tasks()
            .into_iter()
            .find(|t| t.claimed_by.as_deref() == Some(principal.id.as_str()))
            .map(|t| t.components)
            .unwrap_or_default()
    } else {
        state.manager.normalize_components(&req.components)?
    };
    Ok(Json(state.manager.spawn(req, &principal).await?))
}

async fn get_agent(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Agent>, ApiError> {
    state
        .store
        .get_agent(&id)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("no such agent: {id}")))
}

/// An empty message is noise in someone's inbox (hx7t).
fn require_body(req: &SendRequest) -> Result<(), ApiError> {
    if req.body.trim().is_empty() {
        return Err(ApiError::bad_request("`body` must not be empty"));
    }
    Ok(())
}

async fn send_to_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Extension(SenderProject(from_project)): Extension<SenderProject>,
    Path(id): Path<String>,
    Json(mut req): Json<SendRequest>,
) -> Result<Json<Message>, ApiError> {
    require_body(&req)?;
    let agent = state
        .store
        .get_agent(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such agent: {id}")))?;
    req.reply_to = own_reply_id(&state, req.reply_to.take())?;
    let msg = state
        .manager
        .send_from(
            principal.id,
            from_project,
            ToTarget::Agent(agent.id),
            req.kind,
            req.body,
            req.when,
            req.reply_to,
        )
        .await?;
    Ok(Json(msg))
}

async fn interrupt_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<InterruptRequest>,
) -> Result<Json<bridle_api::types::InterruptResponse>, ApiError> {
    require_not_worker(&state, &principal).await?;
    Ok(Json(
        state
            .manager
            .interrupt(&id, req.drop_held, &principal)
            .await?,
    ))
}

async fn stop_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<StopRequest>,
) -> Result<Json<Agent>, ApiError> {
    require_not_worker(&state, &principal).await?;
    Ok(Json(state.manager.stop(&id, req.now, &principal).await?))
}

async fn resume_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<ResumeRequest>,
) -> Result<Json<Agent>, ApiError> {
    require_not_worker(&state, &principal).await?;
    Ok(Json(
        state
            .manager
            .resume(&id, req.ignore_budget, &principal)
            .await?,
    ))
}

async fn renew_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    // `RenewRequest.ignore_budget` is accepted and ignored: renew never waits on a hold.
    Json(_req): Json<RenewRequest>,
) -> Result<Json<Agent>, ApiError> {
    require_not_worker(&state, &principal).await?;
    Ok(Json(state.manager.renew(&id, &principal).await?))
}

async fn remove_agent(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(q): Query<RemoveQuery>,
) -> Result<StatusCode, ApiError> {
    require_not_worker(&state, &principal).await?;
    state
        .manager
        .remove(&id, q.force, q.delete_branch, &principal)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn transcript(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<TranscriptQuery>,
) -> Result<Json<Vec<TranscriptLine>>, ApiError> {
    let agent = state
        .store
        .get_agent(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such agent: {id}")))?;
    let path = state.workspace.transcript(&agent.id);
    let entries =
        bridle_claude::transcript::read_lines(&path, q.since, q.limit.unwrap_or(500) as usize)
            .map_err(|e| {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", e.to_string())
            })?;
    Ok(Json(
        entries
            .into_iter()
            .map(|e| TranscriptLine {
                n: e.n as u64,
                t_ms: e.t_ms,
                dir: e.dir,
                line: e.line,
            })
            .collect(),
    ))
}

// ---------- messages ----------

async fn resolve_to(
    store: &Store,
    principal: &Principal,
    raw: Option<&str>,
) -> Result<Option<String>, ApiError> {
    Ok(match raw {
        None => None,
        Some("me") => Some(match principal.kind {
            PrincipalKind::Human => principal.id.clone(),
            PrincipalKind::Agent => {
                let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
                store
                    .get_agent(name)
                    .await?
                    .map(|a| a.id)
                    .unwrap_or_else(|| principal.id.clone())
            }
            _ => principal.id.clone(),
        }),
        Some("human") => Some("human".to_string()),
        Some(other) => Some(match store.get_agent(other).await? {
            Some(a) => a.id,
            None => other.to_string(),
        }),
    })
}

async fn resolve_from(store: &Store, raw: Option<&str>) -> Result<Option<String>, ApiError> {
    Ok(match raw {
        None => None,
        Some("human") => Some("human".to_string()),
        Some(other) => Some(match store.get_agent(other).await? {
            Some(a) => format!("agent:{}", a.name),
            None => other.to_string(),
        }),
    })
}

async fn list_messages(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<MessageQuery>,
) -> Result<Json<Vec<Message>>, ApiError> {
    let to = resolve_to(&state.store, &principal, q.to.as_deref()).await?;
    let from = resolve_from(&state.store, q.from.as_deref()).await?;
    // A visitor and the local principal of its name read one inbox (br-x6s4).
    let inboxes = match &to {
        Some(to) => crate::principal_wake::shared_inbox(&state.store, &state.project, to)
            .await?
            .into_iter()
            .map(Some)
            .collect(),
        None => vec![None],
    };
    let mut msgs = Vec::new();
    for to in inboxes {
        let query = crate::store::ListMessages {
            to,
            from: from.clone(),
            unread: q.unread,
            limit: q.limit,
        };
        msgs.extend(state.store.list_messages(query).await?);
    }
    msgs.sort_by_key(|m| m.created_at);
    if let Some(limit) = q.limit {
        msgs.drain(..msgs.len().saturating_sub(limit as usize));
    }
    if let Some(id) = &q.id {
        msgs.retain(|m| &m.id == id);
    }
    if let Some(secs) = q.since_secs {
        let cutoff =
            Utc::now() - chrono::Duration::seconds(secs.min(i64::MAX as u64 / 1000) as i64);
        msgs.retain(|m| m.created_at >= cutoff);
    }
    // What an agent or external principal is handed from its own inbox is read; messages the
    // query filtered out never were handed over, so they stay as they are.
    if q.mark_read && !matches!(principal.kind, PrincipalKind::Human | PrincipalKind::Local) {
        let mine = resolve_to(&state.store, &principal, Some("me")).await?;
        // Reading them here acknowledges what a wait printed earlier.
        let ids: Vec<String> = msgs.iter().map(|m| m.id.clone()).collect();
        state.waiters.forget_unacked(&ids);
        let mine = mine.unwrap_or_default();
        let inbox =
            crate::principal_wake::shared_inbox(&state.store, &state.project, &mine).await?;
        let yields = crate::principal_wake::yields_to_local(&state.waiters, &inbox, &mine);
        for m in msgs.iter_mut().filter(|m| {
            !yields
                && inbox.contains(&m.to)
                && !matches!(m.state, MessageState::Read | MessageState::Dropped)
        }) {
            mark_read_by(
                &state,
                &m.id,
                &principal.id,
                serde_json::json!({"channel": bridle_api::types::channel::INBOX}),
            )
            .await;
            m.state = MessageState::Read;
        }
    }
    Ok(Json(msgs))
}

/// A bare external name (`advisor`, `advisor/<name>`, `aide`, `orchestrator`, `mail`,
/// optional `@suffix`) is `external:<name>` when no agent has that name; anything else is unchanged.
pub(crate) async fn canonical_target(store: &Store, to_raw: &str) -> Result<String, ApiError> {
    let base = to_raw.split(['/', '@']).next().unwrap_or(to_raw);
    if matches!(base, "advisor" | "orchestrator" | "aide" | "mail")
        && store.get_agent(to_raw).await?.is_none()
    {
        return Ok(format!("external:{to_raw}"));
    }
    Ok(to_raw.to_string())
}

/// The principal id a `--watcher` names, so a typo is refused rather than never notified. One
/// on another project is recorded as a remote watcher, told through the outbox.
async fn watcher_principal(state: &AppState, raw: &str) -> Result<PrincipalId, ApiError> {
    let name = match crate::address::resolve(state, raw).await?.dest {
        crate::address::Dest::Here(name) => name,
        crate::address::Dest::There { project, to } => {
            return Ok(format!("{REMOTE_WATCHER}{to}@{project}"));
        }
    };
    let store = &state.store;
    if name == "human" || name.starts_with("human@") || name.starts_with("external:") {
        crate::address::check_local(state, &name).await?;
        resolve_targets_in(store, &name).await?;
        return Ok(name);
    }
    let agent = name.strip_prefix("agent:").unwrap_or(&name);
    let agent = store
        .get_agent(agent)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such watcher: {raw}")))?;
    Ok(format!("agent:{}", agent.name))
}

const NAMES_HINT: &str =
    "; `bridle recipients` lists the names here, `name@project` is one on another";

/// Resolves a `to` string (`human`, `external:NAME`, `role:NAME` or an agent) to
/// its delivery targets; unknown recipients are a 404.
async fn resolve_targets_in(store: &Store, to_raw: &str) -> Result<Vec<ToTarget>, ApiError> {
    let to_raw = canonical_target(store, to_raw).await?;
    let to_raw = to_raw.as_str();
    Ok(if to_raw == "human" {
        vec![ToTarget::Human]
    } else if to_raw.starts_with("human@") {
        if !store.external_exists(to_raw).await? {
            return Err(ApiError::not_found(format!("no such recipient: {to_raw}")));
        }
        vec![ToTarget::External(to_raw.to_string())]
    } else if let Some(name) = to_raw.strip_prefix("external:") {
        let (owner, advisor) = match split_named(name) {
            Some((o, a)) => (o, Some(a)),
            None => (name.to_string(), None),
        };
        if advisor.as_deref().is_some_and(|a| !valid_advisor_name(a))
            || !store.external_exists(&owner).await?
        {
            let hint = if owner == "aide" {
                "; this daemon has no aide: send to `human`, or file a ticket with --for-human"
            } else {
                NAMES_HINT
            };
            return Err(ApiError::not_found(format!(
                "no such recipient: {to_raw}{hint}"
            )));
        }
        // A named advisor's mail waits in its own inbox, running or not (hwek). A machine
        // suffix is another daemon's session, normally routed there before this (`send_route`);
        // what is left goes to that machine's shared visitor inbox, marked.
        match advisor {
            Some(_) if to_raw.contains('@') => {
                vec![ToTarget::External(format!("external:{owner}"))]
            }
            _ => vec![ToTarget::External(to_raw.to_string())],
        }
    } else if let Some(role) = to_raw.strip_prefix("role:") {
        let matching: Vec<ToTarget> = store
            .list_agents(false)
            .await?
            .into_iter()
            .filter(|a| a.role == role)
            .map(|a| ToTarget::Agent(a.id))
            .collect();
        if matching.is_empty() {
            return Err(ApiError::not_found(format!(
                "no live agents with role: {role}"
            )));
        }
        matching
    } else {
        // `agent:<name>` is the form agents carry as their own id, so it works as an address.
        let name = to_raw.strip_prefix("agent:").unwrap_or(to_raw);
        let agent = store.get_agent(name).await?.ok_or_else(|| {
            ApiError::not_found(format!("no such recipient: {to_raw}{NAMES_HINT}"))
        })?;
        vec![ToTarget::Agent(agent.id)]
    })
}

/// `resolve_targets` for callers with no HTTP error to give (`@name` mentions): `None` for a
/// recipient that does not exist.
pub(crate) async fn resolve_name(store: &Store, name: &str) -> Option<Vec<ToTarget>> {
    resolve_targets_in(store, name).await.ok()
}

async fn resolve_targets(state: &AppState, to_raw: &str) -> Result<Vec<ToTarget>, ApiError> {
    if bridle_api::address::bare(to_raw) == "aide" && !state.store.external_exists("aide").await? {
        let home = state.outbox.bridle_home();
        let others: Vec<String> = bridle_api::address::Known::load(home)
            .projects
            .into_iter()
            .filter(|p| *p != state.project && !p.ends_with("-home"))
            .map(|p| format!("aide@{p}"))
            .collect();
        let others = match others.as_slice() {
            [] => String::new(),
            o => format!(": {}", o.join(", ")),
        };
        return Err(ApiError::not_found(format!(
            "no such recipient: {to_raw}; no aide listens on {}; an aide is per project{others}. \
             Or send to `human`, or file a ticket with --for-human",
            state.project
        )));
    }
    resolve_targets_in(&state.store, to_raw).await
}

/// Queues one message for `home`'s daemon in this daemon's outbox and starts a delivery try in
/// the background; returns the outbox id and that try.
async fn enqueue_to_home(
    state: &AppState,
    home: &str,
    from: &str,
    to: &str,
    from_project: Option<String>,
    msg: (MessageKind, &str, When, Option<String>),
) -> Result<(String, tokio::task::JoinHandle<()>), ApiError> {
    let (kind, body, when, reply_to) = msg;
    let oid = state
        .store
        .outbox_enqueue(crate::store::OutboxRow {
            id: String::new(),
            project: home.to_string(),
            from: from.to_string(),
            to: to.to_string(),
            kind,
            body: body.to_string(),
            reply_to,
            from_project,
            when,
            attempts: 0,
            last_error: None,
        })
        .await?;
    let outbox = state.outbox.clone();
    let home = home.to_string();
    let first_try = tokio::spawn(async move { outbox.flush(&home).await });
    Ok((oid, first_try))
}

/// The answer for a message queued for another daemon, after a short wait for the first try so
/// the sender learns at once that the recipient there has no waiter.
async fn forwarded_answer(
    state: &AppState,
    project: &str,
    first_try: tokio::task::JoinHandle<()>,
    mut msg: Message,
) -> (Message, Vec<String>) {
    let _ = tokio::time::timeout(crate::outbox::FIRST_TRY_WAIT, first_try).await;
    let no_waiter = state.outbox.take_no_waiter(&msg.id);
    for to in &no_waiter {
        add_note(&mut msg, no_waiter_note(to, project));
    }
    (msg, no_waiter)
}

/// A visitor with a recorded home gets its mail forwarded there through the outbox (3haz P2),
/// so its own waiter on its own daemon wakes for it. `None` means keep it here: not a visitor,
/// a token with no home (minted before the field), or a home we can't forward to now.
async fn forward_to_home(
    state: &AppState,
    from: &str,
    from_project: &Option<String>,
    target: &ToTarget,
    req: (&MessageKind, &str, When, &Option<String>),
) -> Result<Option<(Message, Vec<String>)>, ApiError> {
    let ToTarget::External(id) = target else {
        return Ok(None);
    };
    // A direct token with a recorded home (the machine's own orchestrator, br-j86p) forwards
    // like a visitor's; for it the name is the whole id.
    let to = id.split_once('@').map_or(id.as_str(), |(to, _)| to);
    let mut recorded = state.store.visitor_home(id).await?;
    if id == crate::wake::ORCHESTRATOR {
        // The machine's one orchestrator hears mail where its waiter is, which is not always
        // its recorded home (br-dg5g).
        match crate::wake::orchestrator_waiter(state.outbox.bridle_home()) {
            Some(w) if w == state.project => return Ok(None),
            Some(w) if state.outbox.check_destination(&w).is_ok() => recorded = Some(w),
            Some(_) => {}
            None if crate::wake::orchestrator_mail_unwatched(
                state.outbox.bridle_home(),
                state.waiters.open_count(),
            ) =>
            {
                tracing::warn!(
                    project = %state.project,
                    "mail for external:orchestrator but no waiter is open anywhere on this \
                     machine: it will sit unread until one starts"
                );
            }
            None => {}
        }
    }
    let Some(home) = recorded else {
        return Ok(None);
    };
    if home == state.project {
        // A visitor that listens here shares the local inbox of its name, so it stays (br-x6s4).
        let owner = id.split_once('@').map(|(owner, _)| owner);
        if owner.is_some_and(|o| o != crate::wake::ORCHESTRATOR) {
            return Ok(None);
        }
        // The orchestrator shares no inbox: keeping its mail would hand it to the local one of
        // the same name (its old home, before it moved), so refuse rather than loop it (x8c8).
        return Err(ApiError::bad_request(format!(
            "{id}'s recorded home is this daemon's own project ('{home}'), so it would loop back \
             to the local {to}: re-pair it with `bridle token pair` against its current home"
        )));
    }
    if let Err(why) = state.outbox.check_destination(&home) {
        tracing::warn!(visitor = %id, home, why, "visitor's home unreachable: keeping the mail here");
        return Ok(None);
    }
    let (kind, body, when, reply_to) = req;
    let from = if from.contains('@') {
        from.to_string()
    } else {
        format!("{from}@{}", state.outbox.machine_name())
    };
    let (oid, first_try) = enqueue_to_home(
        state,
        &home,
        &from,
        to,
        from_project.clone(),
        (*kind, body, when, reply_to.clone()),
    )
    .await?;
    let msg = pending_forward(oid, from, id.clone(), (*kind, body, when, reply_to.clone()));
    Ok(Some(forwarded_answer(state, &home, first_try, msg).await))
}

/// The answer for a message sitting in the outbox for its home daemon.
fn pending_forward(
    oid: String,
    from: String,
    to: String,
    msg: (MessageKind, &str, When, Option<String>),
) -> Message {
    let (kind, body, when, reply_to) = msg;
    Message {
        id: oid.clone(),
        from,
        to,
        kind,
        body: body.to_string(),
        reply_to,
        when,
        state: MessageState::Pending,
        created_at: Utc::now(),
        written_at: None,
        delivered_at: None,
        read_at: None,
        answered_by: None,
        answered_reply: None,
        answered_line: None,
        incident_task: None,
        from_project: None,
        from_address: None,
        to_address: None,
        reply_id: None,
        recipient_note: Some(format!("forwarded to its home daemon, outbox {oid}")),
    }
}

/// Where a reply to message `id` goes (br-eupm): the principal that sent it, on the daemon it
/// sent from. `(None, from)` is a sender on this daemon; `(Some(project), to)` is one on another
/// daemon, reached through the outbox. Fails, with the command that does work, when the original
/// is unknown or its daemon can't be forwarded to, rather than leaving a reply nobody reads.
async fn reply_route(state: &AppState, id: &str) -> Result<(Option<String>, String), ApiError> {
    let original = state.store.get_message(id).await?.ok_or_else(|| {
        ApiError::not_found(format!(
            "no message {id} to reply to: check the id with `bridle inbox --all --json`, or \
             name the recipient: `bridle send <to> --reply-to {id} <text>`"
        ))
    })?;
    // `from_project` is the stored one, else the forwarding daemon's (old mail).
    let project = original.from_project.clone();
    if project.as_deref().is_none_or(|p| p == state.project) {
        // A cross-project `send --project` from before the project was recorded lands as the bare
        // role, so a reply to an aide or advisor nobody is running here is almost certainly
        // misdirected (br-fjar).
        if project.is_none()
            && let Some(role) = original.from.strip_prefix("external:")
            && matches!(role, "aide" | "advisor")
            && !state.sessions.has_identity(role)
        {
            return Err(ApiError::bad_request(format!(
                "message {id} is from {}, but no {role} session is running on this daemon \
                 ('{}'); if it came from another project's {role}, answer it there: \
                 `bridle send {role}@<project> <text>`",
                original.from, state.project
            )));
        }
        return Ok((None, original.from));
    }
    let daemon = project.unwrap_or_default();
    // The sender's label carries its machine; on its own daemon the name is the whole id.
    let to = original
        .from
        .split_once('@')
        .map_or(original.from.as_str(), |(name, _)| name)
        .to_string();
    if let Err(why) = state.outbox.check_destination(&daemon) {
        let name = bridle_api::address::bare(&to);
        return Err(ApiError::bad_request(format!(
            "can't route the reply to {name}@{daemon} (where message {id} came from): {why}; \
             once that is fixed, or to send elsewhere, name the recipient: \
             `bridle send {name}@{daemon} <text>`"
        )));
    }
    Ok((Some(daemon), to))
}

/// A `--reply-to` id as this daemon numbered it: `m-0042@<this project>` loses its suffix, and
/// another project's is refused, since the same number names a different message there.
fn own_reply_id(state: &AppState, id: Option<String>) -> Result<Option<String>, ApiError> {
    let Some(id) = id else { return Ok(None) };
    match id.split_once('@') {
        None => Ok(Some(id)),
        Some((bare, project)) if project == state.project => Ok(Some(bare.to_string())),
        Some((_, project)) => Err(ApiError::bad_request(format!(
            "message {id} is held by '{project}', not '{}': run `bridle send --reply-to {id} \
             <text>` so it goes to that daemon",
            state.project
        ))),
    }
}

/// Where a send goes when not simply to a recipient on this daemon: a reply with no `to`
/// follows the original's sender; a `to` naming a sender on another daemon goes back there, with
/// or without `reply_to` (br-rvhn). `None` leaves `to` to be resolved here.
async fn send_route(
    state: &AppState,
    to: Option<&str>,
    reply_to: Option<&str>,
) -> Result<Option<(Option<String>, String)>, ApiError> {
    let Some(to) = to else {
        return match reply_to {
            Some(id) => Ok(Some(reply_route(state, id).await?)),
            None => Ok(None),
        };
    };
    if !to.starts_with("external:") {
        return Ok(None);
    }
    if let Some(id) = reply_to
        && let Some(original) = state.store.get_message(id).await?
        && original.from_project.is_some_and(|p| p != state.project)
    {
        // `to` is the original's sender: its full label, or for a named advisor (never
        // ambiguous with a role every daemon has) the name without the machine.
        if original.from == to || original.from.split_once('@').is_some_and(|(n, _)| n == to) {
            return Ok(Some(reply_route(state, id).await?));
        }
    }
    Ok(None)
}

/// A named advisor on another machine (`external:advisor/<name>@<machine>`) that no route
/// reached. Fails rather than let the mail be moved to a shared inbox on some other daemon, which
/// the advisor never reads (br-rvhn). `Ok` for any other address, and where the mail would stay
/// on this daemon with no better place known.
async fn refuse_misrouting_advisor(state: &AppState, to: &str) -> Result<(), ApiError> {
    let Some((owner, name)) = to.strip_prefix("external:").and_then(split_named) else {
        return Ok(());
    };
    if !owner.contains('@') {
        return Ok(());
    }
    let how = format!("name the project it runs in: `bridle send advisor/{name}@<project> <text>`");
    if let Some(home) = state
        .store
        .visitor_home(&format!("external:{owner}"))
        .await?
        && home != state.project
        && state.outbox.check_destination(&home).is_ok()
    {
        return Err(ApiError::bad_request(format!(
            "can't deliver to {to}: no message from it has reached '{}', so its project is \
             unknown (nothing was sent to the shared advisor inbox on '{home}'); {how}",
            state.project
        )));
    }
    Ok(())
}

async fn send_message(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Extension(SenderProject(from_project)): Extension<SenderProject>,
    Json(mut req): Json<SendRequest>,
) -> Result<Json<Vec<Message>>, ApiError> {
    require_body(&req)?;
    req.reply_to = own_reply_id(&state, req.reply_to.take())?;
    // `advisor/<name>@<machine>` means the same as with `external:` in front, routing included.
    let to = match req.to.as_deref() {
        Some(to) => Some(canonical_target(&state.store, to).await?),
        None => None,
    };
    let mut routed = send_route(&state, to.as_deref(), req.reply_to.as_deref()).await?;
    let mut use_instead = None;
    if routed.is_none()
        && let Some(to) = to.as_deref()
    {
        let resolved = crate::address::resolve(&state, to).await?;
        use_instead = resolved.note;
        routed = Some(match resolved.dest {
            crate::address::Dest::Here(to) => (None, to),
            crate::address::Dest::There { project, to } => (Some(project), to),
        });
    }
    if let Some((Some(project), to)) = &routed {
        if req.task.is_some() {
            return Err(ApiError::bad_request(
                "--task isn't supported for another project's daemon yet",
            ));
        }
        let from = if principal.id.contains('@') {
            principal.id.clone()
        } else {
            format!("{}@{}", principal.id, state.outbox.machine_name())
        };
        let msg = (req.kind, req.body.as_str(), req.when, req.reply_to.clone());
        let (oid, first_try) = enqueue_to_home(
            &state,
            project,
            &from,
            to,
            from_project.clone(),
            msg.clone(),
        )
        .await?;
        let mut pending = pending_forward(oid, from, to.clone(), msg);
        pending.to_address = Some(bridle_api::address::display(to, Some(project)));
        let mut sent = forwarded_answer(&state, project, first_try, pending)
            .await
            .0;
        if let Some(note) = use_instead {
            add_note(&mut sent, note);
        }
        return Ok(Json(vec![sent]));
    }
    let to_raw = match (&routed, to.as_deref()) {
        (Some((_, to)), _) => to.as_str(),
        (None, Some(to)) => to,
        (None, None) => {
            return Err(ApiError::bad_request(
                "`to` is required (or `reply_to`, to answer a message's sender)",
            ));
        }
    };
    refuse_misrouting_advisor(&state, to_raw).await?;
    crate::address::check_local(&state, to_raw).await?;
    let targets = resolve_targets(&state, to_raw).await?;
    let named = to_raw.strip_prefix("external:").and_then(split_named);
    let fell_back = match (&named, targets.first()) {
        (Some((_, name)), Some(ToTarget::External(to))) if !to.contains('/') => {
            Some((name.clone(), to.clone()))
        }
        _ => None,
    };
    let not_running = match &named {
        Some((_, name)) if fell_back.is_none() && !state.sessions.is_running(name) => {
            Some(name.clone())
        }
        _ => None,
    };
    // The full text goes on the task's thread (an unknown task fails here,
    // before anything is sent); recipients get a short pointer to it.
    let body = match req.task.as_deref() {
        Some(task_id) => {
            let task = state
                .tasks
                .note_task(task_id, &principal.id, &req.body)
                .await?;
            emit_comment(&state, principal.id.clone(), &task, &req.body, &targets).await;
            let first = req
                .body
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            format!("{}: comment added\n{first}", task.id)
        }
        None => req.body.clone(),
    };
    let body = match &fell_back {
        Some((name, _)) => crate::sessions::originally_for(name, &body),
        None => body,
    };
    let mut msgs = Vec::with_capacity(targets.len());
    let mut unwaited = Vec::new();
    for target in targets {
        let home_req = (&req.kind, body.as_str(), req.when, &req.reply_to);
        if let Some((msg, _)) =
            forward_to_home(&state, &principal.id, &from_project, &target, home_req).await?
        {
            msgs.push(msg);
            continue;
        }
        let no_waiter = is_unwaited(&state, &principal.id, &target).await?;
        let msg = state
            .manager
            .send_from(
                principal.id.clone(),
                from_project.clone(),
                target,
                req.kind,
                body.clone(),
                req.when,
                req.reply_to.clone(),
            )
            .await?;
        if no_waiter {
            unwaited.push(msgs.len());
        }
        let mut msg = msg;
        if let Some(stored) = state.store.get_message(&msg.id).await? {
            msg.to_address = stored.to_address;
        }
        msgs.push(msg);
    }
    // The note may have landed just before this request: the session never read it, and the
    // identity's next session would be handed it (br-p3vy). Same rule as when the note lands.
    if req.body.contains(crate::handover::REQUEST_MARKER) {
        for m in &msgs {
            if let Some(role) = m.to.strip_prefix("external:") {
                let role = role.split('@').next().unwrap_or(role);
                let recent = state.store.list_handovers().await?.into_iter().any(|h| {
                    h.role == role && Utc::now() - h.created_at < chrono::Duration::seconds(120)
                });
                if recent {
                    state.store.close_handover_requests(&m.to).await?;
                }
            }
        }
    }
    let note = match (not_running, fell_back) {
        (Some(name), _) => Some(format!(
            "{name} isn't running; waiting in its inbox on {}",
            state.project
        )),
        (None, Some((name, inbox))) => Some(format!(
            "no route to {name}'s own daemon; left in {inbox} on {}, marked for advisor/{name}",
            state.project
        )),
        _ => None,
    };
    if let Some(note) = note {
        for m in &mut msgs {
            m.recipient_note = Some(note.clone());
        }
    }
    for i in unwaited {
        let to = msgs[i].to.clone();
        add_note(&mut msgs[i], no_waiter_note(&to, &state.project));
    }
    if let Some(note) = use_instead {
        for m in &mut msgs {
            add_note(m, note.clone());
        }
    }
    Ok(Json(msgs))
}

/// Who may touch schedules: the human any; an agent or an external its own (their schedules
/// can only target themselves); anyone else none.
fn schedule_actor_ok(principal: &Principal) -> Result<(), ApiError> {
    match principal.kind {
        PrincipalKind::Human | PrincipalKind::Agent | PrincipalKind::External => Ok(()),
        _ => Err(ApiError::forbidden(
            "only agents, externals and the human use schedules",
        )),
    }
}

/// `POST /v1/schedules`.
async fn add_schedule(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<ScheduleAddRequest>,
) -> Result<Json<Schedule>, ApiError> {
    schedule_actor_ok(&principal)?;
    if req.body.trim().is_empty() {
        return Err(ApiError::bad_request("message text must not be empty"));
    }
    let target = match req.to.as_deref() {
        Some(t) => canonical_target(&state.store, t).await?,
        None if principal.kind != PrincipalKind::Human => principal.id.clone(),
        None => return Err(ApiError::bad_request("`to` is required")),
    };
    let bare = |p: &str| p.strip_prefix("agent:").unwrap_or(p).to_string();
    if principal.kind != PrincipalKind::Human && bare(&target) != bare(&principal.id) {
        return Err(ApiError::forbidden(
            "an agent or external may schedule messages only to itself",
        ));
    }
    // The target must exist now; it is looked up again when the message fires.
    resolve_targets(&state, &target).await?;
    let tz_name = req.tz.as_deref().unwrap_or(&state.schedule_timezone);
    let tz = crate::schedule::parse_tz(tz_name).map_err(ApiError::bad_request)?;
    let now = Utc::now();
    let (kind, cron, next) = match (req.at.as_deref(), req.cron.as_deref()) {
        (Some(at), None) => {
            let at = crate::schedule::parse_at(at, tz).map_err(ApiError::bad_request)?;
            if at <= now {
                return Err(ApiError::bad_request(format!(
                    "{} is in the past",
                    at.with_timezone(&tz).format("%Y-%m-%d %H:%M %Z")
                )));
            }
            ("once", None, at)
        }
        (None, Some(expr)) => {
            let cron = crate::schedule::Cron::parse(expr).map_err(ApiError::bad_request)?;
            let next = cron
                .next_after(tz, now)
                .ok_or_else(|| ApiError::bad_request(format!("cron {expr:?} never fires")))?;
            (
                "cron",
                Some(expr.split_whitespace().collect::<Vec<_>>().join(" ")),
                next,
            )
        }
        _ => return Err(ApiError::bad_request("give exactly one of `at` and `cron`")),
    };
    let target = match target.strip_prefix("agent:") {
        Some(_) => target,
        None if state.store.get_agent(&target).await?.is_some() => format!("agent:{target}"),
        None => target,
    };
    let schedule = state
        .store
        .schedule_add(Schedule {
            id: String::new(),
            created_by: principal.id.clone(),
            target,
            body: req.body,
            kind: kind.to_string(),
            cron,
            tz: tz.name().to_string(),
            next_fire_at: Some(next),
            last_fired_at: None,
            state: String::new(),
            created_at: now,
            relation: None,
        })
        .await?;
    Ok(Json(schedule))
}

/// `GET /v1/schedules`.
async fn list_schedules(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<ScheduleListQuery>,
) -> Result<Json<Vec<Schedule>>, ApiError> {
    schedule_actor_ok(&principal)?;
    let owner = (principal.kind != PrincipalKind::Human).then_some(principal.id.as_str());
    let mut list = state.store.schedules_list(owner, q.all).await?;
    if owner.is_some() {
        for s in &mut list {
            let rel = if s.created_by == principal.id {
                "created"
            } else {
                "target"
            };
            s.relation = Some(rel.to_string());
        }
    }
    Ok(Json(list))
}

/// `DELETE /v1/schedules/{id}`. Another agent's schedule reads as not found.
async fn remove_schedule(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    schedule_actor_ok(&principal)?;
    let mine = state
        .store
        .schedule_get(&id)
        .await?
        .filter(|s| principal.kind == PrincipalKind::Human || s.created_by == principal.id);
    if mine.is_none() || !state.store.schedule_remove(&id).await? {
        return Err(ApiError::not_found(format!("no such schedule: {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Sends one scheduled message the way `bridle send` does (from `system`), so it queues and
/// wakes like any other.
pub(crate) async fn send_scheduled(
    state: &AppState,
    target: &str,
    body: &str,
) -> Result<(), String> {
    let targets = resolve_targets(state, target)
        .await
        .map_err(|e| e.message)?;
    for t in targets {
        state
            .manager
            .send(
                "system".to_string(),
                t,
                MessageKind::Note,
                body.to_string(),
                When::Idle,
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `POST /v1/outbox`: mail for a principal on another daemon. Accepted at once, whether or not
/// that daemon is up; the delivery try runs in the background.
async fn send_outbox(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Extension(SenderProject(from_project)): Extension<SenderProject>,
    Json(req): Json<OutboxSendRequest>,
) -> Result<Json<Queued>, ApiError> {
    if req.body.trim().is_empty() {
        return Err(ApiError::bad_request("message text must not be empty"));
    }
    if req.project == state.project {
        return Err(ApiError::bad_request(
            "that is this daemon's own project: send without --project",
        ));
    }
    state
        .outbox
        .check_destination(&req.project)
        .map_err(ApiError::bad_request)?;
    // The receiver believes this label because the token says we are a daemon, so it names the
    // machine the sender is on (a visitor's name already does).
    let from = if principal.id.contains('@') {
        principal.id.clone()
    } else {
        format!("{}@{}", principal.id, state.outbox.machine_name())
    };
    let id = state
        .store
        .outbox_enqueue(crate::store::OutboxRow {
            id: String::new(),
            project: req.project.clone(),
            from,
            to: req.to.clone(),
            kind: req.kind,
            body: req.body,
            reply_to: req.reply_to,
            from_project,
            when: req.when,
            attempts: 0,
            last_error: None,
        })
        .await?;
    let outbox = state.outbox.clone();
    let project = req.project.clone();
    let first_try = tokio::spawn(async move { outbox.flush(&project).await });
    // Wait briefly for the first try so the sender learns of a refusal at once; a slow or
    // absent peer just leaves it queued, still being tried in the background.
    let _ = tokio::time::timeout(crate::outbox::FIRST_TRY_WAIT, first_try).await;
    let (state_now, last_error) = state
        .store
        .outbox_info(&id)
        .await?
        .unwrap_or_else(|| ("queued".to_string(), None));
    let no_waiter = state.outbox.take_no_waiter(&id);
    Ok(Json(Queued {
        no_waiter,
        id,
        project: req.project,
        to: req.to,
        state: state_now,
        last_error,
    }))
}

/// `POST /v1/watch/remote`: the caller watches a task on another project's daemon. This daemon
/// registers it there with its peer token (3haz Q3); the task's updates then come back as
/// ordinary messages through the other daemon's outbox.
async fn remote_watch(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<RemoteWatchRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    if principal.kind == PrincipalKind::Peer {
        return Err(ApiError::forbidden("a peer token may not ask for a watch"));
    }
    if req.project == state.outbox.project() {
        return Err(ApiError::bad_request(
            "that task is on this daemon: watch it without --project",
        ));
    }
    let peer_req = PeerWatchRequest {
        task: req.task,
        who: principal.id,
        home: state.outbox.project().to_string(),
        watch: req.watch,
    };
    match state.outbox.peer_watch(&req.project, &peer_req).await {
        Ok(task) => Ok(Json(task)),
        Err(bridle_api::client::ClientError::Api {
            status,
            code,
            message,
        }) => Err(ApiError::new(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY),
            if code == "not_found" {
                "not_found"
            } else {
                "remote_error"
            },
            message,
        )),
        Err(e) => Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "unreachable",
            e.to_string(),
        )),
    }
}

/// `POST /v1/watch`: a peer daemon watches a task here for one of its principals. Recorded as
/// a `remote:<who>@<home>` watcher; its `task_update`s are queued for `home` (see
/// [`emit_task_change`]). Peer tokens only: that is also why `who` is believed.
async fn peer_watch(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<PeerWatchRequest>,
) -> Result<Json<Ticket>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("this takes a peer token"));
    }
    if req.watch
        && let Err(why) = state.outbox.check_destination(&req.home)
    {
        return Err(ApiError::bad_request(format!(
            "can't send updates back to '{}': {why}",
            req.home
        )));
    }
    let watcher = format!("{REMOTE_WATCHER}{}@{}", req.who, req.home);
    let (task, changed) = state
        .tasks
        .set_watching(&req.task, &watcher, req.watch)
        .await?;
    if changed {
        let _ = state
            .emitter
            .emit(
                event_kind::TASK_WATCHING,
                watcher,
                None,
                serde_json::json!({"task": task.id, "watching": req.watch}),
            )
            .await;
    }
    Ok(Json(task))
}

/// Queues a `task_update` for a remote watcher in this daemon's outbox: delivery, retry, order
/// and dedup are the outbox's. Returns whether `watcher` was one.
async fn send_to_remote_watcher(
    state: &AppState,
    actor: &str,
    watcher: &str,
    line: &str,
) -> Result<bool, ApiError> {
    let Some(rest) = watcher.strip_prefix(REMOTE_WATCHER) else {
        return Ok(false);
    };
    let Some((to, home)) = rest.rsplit_once('@') else {
        return Ok(false);
    };
    let from = if actor.contains('@') {
        actor.to_string()
    } else {
        format!("{actor}@{}", state.outbox.machine_name())
    };
    enqueue_to_home(
        state,
        home,
        &from,
        to,
        crate::sender::project(actor),
        (MessageKind::TaskUpdate, line, Default::default(), None),
    )
    .await?;
    Ok(true)
}

/// `POST /v1/hello`: a peer daemon says it is back; its queue here is flushed at once. Only a
/// peer token may call it.
async fn hello(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<HelloRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("hello takes a peer token"));
    }
    let outbox = state.outbox.clone();
    tokio::spawn(async move { outbox.peer_is_back(&req.daemon).await });
    Ok(Json(serde_json::json!({})))
}

/// `POST /v1/connect-back`: a peer on another machine asks whether this one can reach `addr`
/// (its own tailnet address), which the peer's own firewall may be blocking. Only a peer token
/// may call it.
async fn connect_back(
    Extension(principal): Extension<Principal>,
    Json(req): Json<ConnectBackRequest>,
) -> Result<Json<ConnectBackResponse>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("connect-back takes a peer token"));
    }
    let addr: std::net::SocketAddr = req
        .addr
        .parse()
        .map_err(|_| ApiError::bad_request("addr must be ip:port"))?;
    let connect = tokio::net::TcpStream::connect(addr);
    let reachable = matches!(
        tokio::time::timeout(std::time::Duration::from_secs(5), connect).await,
        Ok(Ok(_))
    );
    Ok(Json(ConnectBackResponse { reachable }))
}

/// `POST /v1/forward`: a message from another daemon's outbox. Only a peer token may call it,
/// which is also why its `from` is believed. A repeat (same origin) is acknowledged with the
/// ids it got the first time and delivers nothing.
async fn forward(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<ForwardRequest>,
) -> Result<Json<ForwardAck>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("forwarding takes a peer token"));
    }
    if req.body.trim().is_empty() {
        return Err(ApiError::bad_request("message text must not be empty"));
    }
    let origin = (
        req.origin_machine.clone(),
        req.origin_daemon.clone(),
        req.origin_id.clone(),
    );
    if let Some(message_ids) = state.store.forwarded_seen(&origin).await? {
        // The first answer may be the one that was lost: say again who isn't waiting.
        let mut no_waiter = Vec::new();
        for id in &message_ids {
            if let Some(m) = state.store.get_message(id).await?
                && is_session_address(&m.to)
                && !matches!(m.state, MessageState::Read | MessageState::Dropped)
                && no_waiter_for(&state, &m.to).await?
            {
                no_waiter.push(m.to);
            }
        }
        return Ok(Json(ForwardAck {
            message_ids,
            no_waiter,
        }));
    }
    // An older peer names no sender project: its daemon's is where such mail came from.
    let from_project = Some(
        req.from_project
            .clone()
            .filter(|p| bridle_api::address::valid_project(p))
            .unwrap_or_else(|| req.origin_daemon.clone()),
    );
    // The sender's CLI may not have known this project's name (an agent's can't), and then
    // passes `name@<this project>` along.
    let own = format!("@{}", state.project);
    let to = canonical_target(&state.store, req.to.strip_suffix(&own).unwrap_or(&req.to)).await?;
    refuse_misrouting_advisor(&state, &to).await?;
    crate::address::check_local(&state, &to).await?;
    let targets = resolve_targets(&state, &to).await?;
    // A named advisor left in a shared inbox keeps its name in the body, as a local send does.
    let body = match (
        to.strip_prefix("external:").and_then(split_named),
        targets.first(),
    ) {
        (Some((_, name)), Some(ToTarget::External(id))) if !id.contains('/') => {
            crate::sessions::originally_for(&name, &req.body)
        }
        _ => req.body.clone(),
    };
    let mut message_ids = Vec::with_capacity(targets.len());
    let mut no_waiter = Vec::new();
    let mut unwaited = Vec::new();
    for target in targets {
        let home_req = (&req.kind, body.as_str(), req.when, &req.reply_to);
        if let Some((msg, theirs)) =
            forward_to_home(&state, &req.from, &from_project, &target, home_req).await?
        {
            no_waiter.extend(theirs);
            message_ids.push(msg.id);
            continue;
        }
        let waiterless = is_unwaited(&state, &req.from, &target).await?;
        let msg = state
            .manager
            .send_from(
                req.from.clone(),
                from_project.clone(),
                target,
                req.kind,
                body.clone(),
                req.when,
                req.reply_to.clone(),
            )
            .await?;
        message_ids.push(msg.id.clone());
        if waiterless {
            unwaited.push(msg.to);
        }
    }
    state.store.forwarded_record(&origin, &message_ids).await?;
    if matches!(req.kind, MessageKind::Note | MessageKind::Question) {
        no_waiter.extend(unwaited);
    }
    Ok(Json(ForwardAck {
        message_ids,
        no_waiter,
    }))
}

/// `GET /v1/forward/{message_id}`: a peer asks how far a message it forwarded here has got.
async fn forward_state(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<ForwardState>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("this takes a peer token"));
    }
    let msg = state
        .store
        .get_message(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no message {id}")))?;
    Ok(Json(ForwardState { state: msg.state }))
}

/// `GET /v1/outbox/{id}`: where a message the caller sent to another daemon has got to. Only
/// its sender (or the human) may ask.
async fn outbox_entry(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<bridle_api::types::OutboxEntry>, ApiError> {
    let entry = state
        .outbox
        .entry(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no outbox entry {id}")))?;
    let row = state.store.outbox_row(&id).await?;
    let sender = row.map(|r| r.from).unwrap_or_default();
    let me = format!("{}@{}", principal.id, state.outbox.machine_name());
    if principal.kind != PrincipalKind::Human && sender != principal.id && sender != me {
        return Err(ApiError::forbidden("that message is not yours"));
    }
    Ok(Json(entry))
}

/// `GET /v1/recipients`: what the caller can address on this daemon (3haz P7, bp2v).
async fn recipients(
    State(state): State<AppState>,
) -> Result<Json<Vec<bridle_api::types::Recipient>>, ApiError> {
    use bridle_api::types::Recipient;
    let mut out = vec![Recipient {
        address: "human".to_string(),
        kind: "human".to_string(),
    }];
    for agent in state.store.list_agents(false).await? {
        out.push(Recipient {
            address: agent.name,
            kind: "agent".to_string(),
        });
    }
    for t in state.store.list_external_tokens().await? {
        if t.revoked || t.principal.starts_with("peer:") {
            continue;
        }
        let kind = if t.principal.contains('@') {
            "visitor"
        } else {
            "external principal"
        };
        out.push(Recipient {
            address: t.principal,
            kind: kind.to_string(),
        });
    }
    Ok(Json(out))
}

async fn mark_read(
    state: State<AppState>,
    principal: Extension<Principal>,
    id: Path<String>,
) -> Result<Json<Message>, ApiError> {
    set_read_state(state.0, principal.0, id.0, true).await
}

/// Puts a read message back on the unread list (as `delivered`, the state a
/// message has before it's read); a message that isn't read is left alone.
async fn mark_unread(
    state: State<AppState>,
    principal: Extension<Principal>,
    id: Path<String>,
) -> Result<Json<Message>, ApiError> {
    set_read_state(state.0, principal.0, id.0, false).await
}

/// Marks `id` read on behalf of `actor` and says so on the event stream, with the `channel` it
/// was read through (and a waiter's `pid` and `session`, when known).
async fn mark_read_by(state: &AppState, id: &str, actor: &str, channel: serde_json::Value) {
    if let Err(e) = state
        .store
        .set_message_state(id, MessageState::Read, Utc::now())
        .await
    {
        tracing::warn!(message = id, error = %e, "marking a returned message read failed");
        return;
    }
    let _ = state
        .emitter
        .emit(
            bridle_api::types::event_kind::MESSAGE_READ,
            actor.to_string(),
            None,
            read_data(id, channel),
        )
        .await;
}

/// The `message.read` event data: the message plus the channel fields.
fn read_data(id: &str, channel: serde_json::Value) -> serde_json::Value {
    let mut data = serde_json::json!({"message": id});
    if let (Some(d), serde_json::Value::Object(c)) = (data.as_object_mut(), channel) {
        d.extend(c);
    }
    data
}

async fn set_read_state(
    state: AppState,
    principal: Principal,
    id: String,
    read: bool,
) -> Result<Json<Message>, ApiError> {
    if !read && principal.kind != PrincipalKind::Human {
        return Err(ApiError::forbidden(
            "only the human can mark a message unread: what reaches an agent is read",
        ));
    }
    let msg = state
        .store
        .get_message(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such message: {id}")))?;
    let is_recipient = match principal.kind {
        PrincipalKind::Human => msg.to == principal.id,
        PrincipalKind::Agent => {
            let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
            state.store.get_agent(name).await?.map(|a| a.id) == Some(msg.to.clone())
        }
        _ => principal.id == msg.to,
    };
    if !is_recipient && principal.kind != PrincipalKind::Human {
        return Err(ApiError::forbidden("not the recipient of this message"));
    }
    if read {
        state
            .store
            .set_message_state(&id, MessageState::Read, Utc::now())
            .await?;
        let _ = state
            .emitter
            .emit(
                bridle_api::types::event_kind::MESSAGE_READ,
                principal.id,
                None,
                read_data(
                    &id,
                    serde_json::json!({"channel": if principal.kind == PrincipalKind::Human {
                        bridle_api::types::channel::UI
                    } else {
                        bridle_api::types::channel::API
                    }}),
                ),
            )
            .await;
    } else if msg.state == MessageState::Read {
        state
            .store
            .set_message_state(&id, MessageState::Delivered, Utc::now())
            .await?;
    }
    Ok(Json(state.store.get_message(&id).await?.ok_or_else(
        || {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "message vanished",
            )
        },
    )?))
}

// ---------- events ----------

async fn list_events(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(mut q): Query<EventQuery>,
) -> Result<Json<Vec<Event>>, ApiError> {
    // Events store the agent id; accept a name too, like every other
    // endpoint. A removed agent has no row, so its id is used as given.
    if let Some(agent) = &q.agent
        && let Some(a) = state.store.get_agent(agent).await?
    {
        q.agent = Some(a.id);
    }
    // `to` takes the same spellings as a message query's.
    if q.to.is_some() {
        q.to = resolve_to(&state.store, &principal, q.to.as_deref()).await?;
    }
    Ok(Json(state.store.list_events(q).await?))
}

#[derive(Debug, Deserialize)]
struct StreamQuery {
    since: Option<i64>,
}

struct StreamState {
    backfill: std::vec::IntoIter<Event>,
    rx: tokio::sync::broadcast::Receiver<Event>,
    shutdown_rx: watch::Receiver<bool>,
    last_sent: i64,
}

async fn events_stream(
    State(state): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<StreamQuery>,
    headers: axum::http::HeaderMap,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let since = q.since.or_else(|| {
        headers
            .get("last-event-id")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok())
    });
    // Subscribe before backfilling, so nothing appended in between is missed.
    let rx = state.emitter.subscribe();
    // No cursor at all (fresh `--follow`, no `--since`, no `Last-Event-ID`):
    // start at the tail and only stream events that arrive from here, rather
    // than replaying the whole history. A cursor (reconnect, or an explicit
    // `--since`) still backfills from it.
    let backfill = if since.is_some() {
        state
            .store
            .list_events(EventQuery {
                since,
                agent: None,
                kind: None,
                limit: Some(1_000_000),
                message: None,
                to: None,
            })
            .await
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let init = StreamState {
        backfill: backfill.into_iter(),
        rx,
        shutdown_rx: state.shutdown_tx.subscribe(),
        last_sent: since.unwrap_or(0),
    };
    let stream = futures::stream::unfold(init, |mut st| async move {
        loop {
            if let Some(ev) = st.backfill.next() {
                if ev.seq <= st.last_sent {
                    continue;
                }
                st.last_sent = ev.seq;
                return Some((Ok(to_sse(&ev)), st));
            }
            // The emitter keeps a sender alive, so `Closed` never comes; end
            // the stream on shutdown or graceful shutdown waits on the client.
            let recv = tokio::select! {
                r = st.rx.recv() => r,
                _ = st.shutdown_rx.wait_for(|v| *v) => return None,
            };
            match recv {
                Ok(ev) => {
                    if ev.seq <= st.last_sent {
                        continue;
                    }
                    st.last_sent = ev.seq;
                    return Some((Ok(to_sse(&ev)), st));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => return None,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

fn to_sse(ev: &Event) -> SseEvent {
    SseEvent::default()
        .id(ev.seq.to_string())
        .event(ev.kind.clone())
        .data(serde_json::to_string(ev).unwrap_or_default())
}

// ---------- usage / tokens / shutdown ----------

async fn usage(State(state): State<AppState>) -> Result<Json<Usage>, ApiError> {
    Ok(Json(state.store.usage().await?))
}

/// The machine's prompt log (docs/design/agent-host/roles-and-config.md), for the gateway's
/// human-time reports. Not for agents: it records when the human talks to bridle.
async fn interactions(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<InteractionsQuery>,
) -> Result<Json<Vec<Interaction>>, ApiError> {
    if !matches!(principal.kind, PrincipalKind::Human | PrincipalKind::Local) {
        return Err(ApiError::forbidden(
            "only the human or a local reader may read the interaction log",
        ));
    }
    let path = state.bridle_home.join("prompts.jsonl");
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                format!("reading {}: {e}", path.display()),
            ));
        }
    };
    // Bad lines (a torn append, hand edits) are skipped: the log is append-only and best-effort.
    let mut out: Vec<Interaction> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Interaction>(l).ok())
        .filter(|i| q.since.is_none_or(|s| i.at >= s))
        .collect();
    out.sort_by_key(|i| i.at);
    Ok(Json(out))
}

async fn usage_history(
    State(state): State<AppState>,
    Query(q): Query<UsageHistoryQuery>,
) -> Result<Json<Vec<RateLimitPoint>>, ApiError> {
    Ok(Json(
        state.store.rate_limit_history(q.window, q.since).await?,
    ))
}

async fn usage_periods(
    State(state): State<AppState>,
    Query(q): Query<UsagePeriodsQuery>,
) -> Result<Json<UsagePeriods>, ApiError> {
    let five = state
        .store
        .rate_limit_history("five_hour".to_string(), q.since)
        .await?;
    let seven = state
        .store
        .rate_limit_history("seven_day".to_string(), q.since)
        .await?;
    let tz = state
        .schedule_timezone
        .parse::<chrono_tz::Tz>()
        .unwrap_or(chrono_tz::UTC);
    Ok(Json(crate::usage_periods::periods(five, seven, tz)))
}

async fn usage_groups(
    State(state): State<AppState>,
    Query(q): Query<UsageGroupsQuery>,
) -> Result<Json<UsageGroups>, ApiError> {
    let sessions = state.store.usage_sessions(q.since, q.until).await?;
    let history = state
        .store
        .rate_limit_history("seven_day".to_string(), None)
        .await?;
    let points = crate::usage_groups::seven_day_points(&history, q.since, q.until);
    Ok(Json(crate::usage_groups::build(
        sessions,
        points,
        &state.project,
        &state.outbox.machine_name(),
        q.since,
        q.until,
    )))
}

async fn usage_instances(
    State(state): State<AppState>,
    Query(q): Query<UsageInstancesQuery>,
) -> Result<Json<Vec<UsageInstance>>, ApiError> {
    Ok(Json(state.store.usage_instances(q.since).await?))
}

async fn usage_session_list(
    State(state): State<AppState>,
    Query(q): Query<UsageSessionsQuery>,
) -> Result<Json<UsageSessions>, ApiError> {
    Ok(Json(UsageSessions {
        project: state.project.clone(),
        machine: state.outbox.machine_name(),
        sessions: state.store.usage_session_list(q.since).await?,
    }))
}

async fn usage_session_turns(
    State(state): State<AppState>,
    Path((agent_id, session_id)): Path<(String, String)>,
) -> Result<Json<Vec<UsageSessionTurn>>, ApiError> {
    Ok(Json(
        state
            .store
            .usage_session_turns(agent_id, session_id)
            .await?,
    ))
}

async fn usage_series(
    State(state): State<AppState>,
    Path(agent_id): Path<String>,
    Query(q): Query<UsageSeriesQuery>,
) -> Result<Json<UsageSeries>, ApiError> {
    let bucket = q.bucket.unwrap_or_default();
    Ok(Json(
        state.store.usage_series(agent_id, q.since, bucket).await?,
    ))
}

async fn usage_breakdown(
    State(state): State<AppState>,
    Query(q): Query<UsageBreakdownQuery>,
) -> Result<Json<UsageBreakdown>, ApiError> {
    let by = q.by.unwrap_or(UsageGroupBy::Agent);
    Ok(Json(state.store.usage_breakdown(q.since, by).await?))
}

/// `bridle statusline`'s report from an interactive session bridle doesn't
/// host: rate-limit windows go through the same `upsert_rate_limit` path
/// every other source feeds, and the rest becomes one `interactive_usage`
/// row (docs/design/usage-and-budget.md, "Where bridle can see usage").
async fn report_statusline(
    State(state): State<AppState>,
    Json(req): Json<StatusLineReport>,
) -> Result<StatusCode, ApiError> {
    let observed_at = Utc::now();
    for reading in &req.rate_limits {
        state
            .store
            .upsert_rate_limit(RateLimit {
                window: reading.window.clone(),
                status: None,
                utilization: reading.utilization,
                resets_at: reading.resets_at,
                observed_at,
            })
            .await?;
    }
    state
        .store
        .record_interactive_usage(InteractiveUsageRow {
            observed_at,
            session_id: req.session_id,
            model: req.model,
            cost_usd: req.cost_usd,
            context_used_percentage: req.context_used_percentage,
            context_used_tokens: req.context_used_tokens,
            context_max_tokens: req.context_max_tokens,
            identity: req.identity,
            total_input_tokens: req.total_input_tokens,
            total_output_tokens: req.total_output_tokens,
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- tasks ----------

/// `?claimed_by=me` resolves to the caller's own id, same as `resolve_to`'s
/// `"me"` case for messages; anything else is matched against `Ticket::claimed_by`
/// verbatim (that field is the claimant's `PrincipalId`, e.g. `agent:w1`, not
/// the stable agent id `resolve_to`/`resolve_from` resolve names to).
async fn resolve_claimed_by(
    store: &Store,
    principal: &Principal,
    raw: &str,
) -> Result<String, ApiError> {
    Ok(match raw {
        "me" => principal.id.clone(),
        "human" => "human".to_string(),
        other => match store.get_agent(other).await? {
            Some(a) => format!("agent:{}", a.name),
            None => other.to_string(),
        },
    })
}

async fn list_tasks(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<TicketQuery>,
) -> Result<Json<Vec<Ticket>>, ApiError> {
    let tasks = if q.top_tier.unwrap_or(false) {
        state.tasks.highest_startable_tier()
    } else if q.ready.unwrap_or(false) {
        state.tasks.ready_tasks()
    } else {
        state.tasks.list_tasks()
    };
    let tasks: Vec<Ticket> = match q.component.as_deref() {
        Some(id) => tasks
            .into_iter()
            .filter(|t| state.manager.components_match(&t.components, id))
            .collect(),
        None => tasks,
    };
    let tasks: Vec<Ticket> = match q.kind {
        Some(kind) => tasks.into_iter().filter(|t| t.kind == kind).collect(),
        None => tasks,
    };
    let tasks = match q.claimed_by.as_deref() {
        Some(raw) => {
            let claimed_by = resolve_claimed_by(&state.store, &principal, raw).await?;
            tasks
                .into_iter()
                .filter(|t| t.claimed_by.as_deref() == Some(claimed_by.as_str()))
                .collect()
        }
        None => tasks,
    };
    Ok(Json(tasks))
}

async fn new_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<NewTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    let components = state.manager.normalize_components(&req.components)?;
    if let Some(parent) = &req.parent
        && state.tasks.get_task(parent).is_none()
    {
        return Err(TicketError::NotFound(format!("no such task: {parent}")).into());
    }
    let watcher = match &req.watcher {
        Some(w) => Some(watcher_principal(&state, w).await?),
        None => None,
    };
    let mut task = state
        .tasks
        .new_task_for_ticket(
            &req.title,
            req.kind,
            req.body,
            components,
            req.size,
            &principal.id,
            req.ticket,
        )
        .await?;
    // Before the split and the to-do steps, so inherited and claimer watchers stay.
    if let Some(w) = &watcher {
        task = state.tasks.replace_watcher(&task.id, &principal.id, w)?;
    }
    if let Some(parent) = &req.parent {
        task = state
            .tasks
            .split_from(&task.id, parent, &principal.id)
            .await?;
    }
    let task = if req.for_human {
        let human = "human".to_string();
        // A to-do is the requester's own, already approved: skip the pending gate.
        state.tasks.ready_task(&task.id, &principal.id).await?;
        state.tasks.plan_task(&task.id, &principal.id).await?;
        state.tasks.claim_task_unsettled(&task.id, &human).await?;
        state
            .tasks
            .note_created(&task.id, req.priority.unwrap_or_default(), &principal.id)
            .await?
    } else if let Some(priority) = req.priority {
        state
            .tasks
            .set_priority(&task.id, priority, &principal.id)
            .await?
            .0
    } else {
        task
    };
    let _ = state
        .emitter
        .emit(
            event_kind::TASK_CREATED,
            principal.id,
            None,
            serde_json::json!({
                "task": task.id, "kind": task.kind, "state": task.state,
                "priority": task.priority,
            }),
        )
        .await;
    // The PM wakes when a task is readied (`ready_task`), not when one is filed pending.
    Ok(Json(task))
}

/// Any principal files a `pending` task for the PM to triage; the task records who sent it.
async fn submit_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<SubmitTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    file_submission(&state, &principal.id, &principal.id, req)
        .await
        .map(Json)
}

/// `submitter` is who is told of a drop; `creator` is the task's first watcher (the submitter,
/// or its `remote:` form when it lives on another daemon).
async fn file_submission(
    state: &AppState,
    submitter: &str,
    creator: &str,
    req: SubmitTicketRequest,
) -> Result<Ticket, ApiError> {
    let watcher = match &req.watcher {
        Some(w) => Some(watcher_principal(state, w).await?),
        None => None,
    };
    let id = submitter.to_string();
    let body = format!("{SUBMITTED_BY}{id}\n\n{}", req.body);
    let task = state
        .tasks
        .new_task_by(&req.title, req.kind, body, Vec::new(), None, creator)
        .await?;
    if let Some(w) = &watcher {
        state.tasks.replace_watcher(&task.id, creator, w)?;
    }
    let task = state
        .tasks
        .note_task(&task.id, &id, &format!("{SUBMITTED_BY}{id}"))
        .await?;
    let _ = state
        .emitter
        .emit(
            event_kind::TASK_CREATED,
            id.clone(),
            None,
            serde_json::json!({
                "task": task.id, "kind": task.kind, "state": task.state,
                "priority": task.priority,
            }),
        )
        .await;
    state
        .manager
        .note_submission(&task.id, &task.title, &id)
        .await;
    Ok(task)
}

/// `POST /v1/submit/remote`: the caller submits a task to another project's triage. Who may is
/// the same as for mail to another daemon (`send_outbox`).
async fn remote_submit(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<RemoteSubmitRequest>,
) -> Result<Json<Ticket>, ApiError> {
    if principal.kind == PrincipalKind::Peer {
        return Err(ApiError::forbidden("a peer token may not ask to submit"));
    }
    if req.project == state.outbox.project() {
        return Err(ApiError::bad_request(
            "that is this daemon's own project: submit without --project",
        ));
    }
    let peer_req = PeerSubmitRequest {
        who: principal.id,
        home: state.outbox.project().to_string(),
        ticket: req.ticket,
    };
    match state.outbox.peer_submit(&req.project, &peer_req).await {
        Ok(task) => Ok(Json(task)),
        Err(bridle_api::client::ClientError::Api {
            status,
            code: _,
            message,
        }) => Err(ApiError::new(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY),
            "remote_error",
            format!("'{}' did not take the submission: {message}", req.project),
        )),
        Err(e) => Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "unreachable",
            format!(
                "could not submit to '{}' (nothing was filed here, and it is not queued): {e}",
                req.project
            ),
        )),
    }
}

/// `POST /v1/forward/submit/ticket`: a peer daemon files a task here for one of its principals,
/// labelled `<who>@<home>`. Peer tokens only: that is also why `who` is believed. The creator is
/// recorded as `remote:<who>@<home>`, so the task's updates and a drop's reason go back.
async fn peer_submit(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<PeerSubmitRequest>,
) -> Result<Json<Ticket>, ApiError> {
    if principal.kind != PrincipalKind::Peer {
        return Err(ApiError::forbidden("this takes a peer token"));
    }
    if let Err(why) = state.outbox.check_destination(&req.home) {
        return Err(ApiError::bad_request(format!(
            "can't send a reply back to '{}': {why}",
            req.home
        )));
    }
    let submitter = format!("{}@{}", req.who, req.home);
    let creator = format!("{REMOTE_WATCHER}{submitter}");
    file_submission(&state, &submitter, &creator, req.ticket)
        .await
        .map(Json)
}

async fn get_task(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    state
        .tasks
        .get_task(&id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("no such task: {id}")))
}

async fn edit_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<EditTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    let components = req
        .components
        .as_deref()
        .map(|c| state.manager.normalize_components(c))
        .transpose()?;
    // A request that also sets `ticket` is `ticket new --from-task` linking the row to its new
    // file, which puts the pointer in the body.
    if req.body.is_some() && req.ticket.is_none() {
        state.tasks.refuse_body_over_file(&id)?;
    }
    let edited_notice_text = req.title.is_some() || req.body.is_some();
    let task = state
        .tasks
        .edit_task(
            &id,
            &principal.id,
            req.title,
            req.body,
            components,
            req.size,
        )
        .await?;
    let task = match req.ticket.as_deref() {
        Some(t) => state.tasks.set_ticket(&task.id, t).await?,
        None => task,
    };
    if task.kind == bridle_api::types::TicketKind::Incident
        && task.state == bridle_api::types::TicketState::Planned
        && edited_notice_text
    {
        state.manager.incident_updated(&task).await;
    }
    let _ = state
        .emitter
        .emit(
            event_kind::TASK_EDITED,
            principal.id,
            None,
            serde_json::json!({"task": task.id}),
        )
        .await;
    Ok(Json(task))
}

/// `pending` -> `open`. Not for visitors, and not for worker-like roles (same test as
/// [`require_not_worker`]) or the PM: the PM plans what has
/// been readied, it doesn't decide what's wanted.
async fn ready_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_incident_owner(&state, &principal, &id)?;
    if principal.kind == PrincipalKind::Agent {
        let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
        let role = state.store.get_agent(name).await?.map(|a| a.role);
        if role
            .as_deref()
            .is_some_and(|r| r == "project-manager" || state.manager.role_is_worktree(r))
        {
            return Err(ApiError::forbidden(
                "only the human, the orchestrator, an advisor or a manager may ready a task",
            ));
        }
    }
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.ready_task(&id, &principal.id).await?;
    emit_state_change(&state, principal.id.clone(), &task, from).await;
    state.open_watch.ready_effects(&task, &principal.id).await;
    Ok(Json(task))
}

async fn plan_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_incident_owner(&state, &principal, &id)?;
    if principal.id != "human" {
        state.tasks.require_settled(&id)?;
    }
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.plan_task(&id, &principal.id).await?;
    if task.kind == bridle_api::types::TicketKind::Incident {
        state.manager.incident_activated(&task).await;
    }
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

async fn drop_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<DropTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_incident_owner(&state, &principal, &id)?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let was_active = state
        .tasks
        .get_task(&id)
        .is_some_and(|t| t.state == bridle_api::types::TicketState::Planned);
    let was_human_todo = state.tasks.get_task(&id).is_some_and(|t| {
        t.state == bridle_api::types::TicketState::Claimed
            && t.claimed_by.as_deref() == Some("human")
    });
    let task = state
        .tasks
        .drop_task(&id, &req.reason, &principal.id)
        .await?;
    if task.kind == bridle_api::types::TicketKind::Incident && was_active {
        state.manager.incident_resolved(&task, &req.reason).await;
    }
    if let Some(submitter) = submitter_of(&task)
        && submitter != principal.id
    {
        let note = format!(
            "Your submission {} ({}) was declined by {}: {}",
            task.id,
            task.title,
            crate::sender::address(&principal.id),
            req.reason
        );
        // A forwarded submission's submitter lives on another daemon: the outbox takes it home.
        // A foreign session that filed it here is a `remote:` watcher too (br-xgrr).
        let filed = format!("{REMOTE_WATCHER}{submitter}");
        let remote = task
            .watchers
            .iter()
            .find(|w| **w == filed || w.starts_with(&format!("{filed}@")))
            .cloned()
            .unwrap_or_else(|| filed.clone());
        if task.created_by == filed || remote != filed {
            if let Err(e) = send_to_remote_watcher(&state, &principal.id, &remote, &note).await {
                tracing::warn!(task = %task.id, "drop reason not queued: {}", e.message);
            }
        } else {
            state.manager.note_to_submitter(submitter, note).await;
        }
    }
    if was_human_todo && principal.id != "human" {
        state
            .manager
            .note_to_human(format!(
                "To-do {} withdrawn by {}: {}. It's off your list. Reason: {}",
                task.id,
                crate::sender::address(&principal.id),
                task.title,
                req.reason
            ))
            .await;
    }
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

async fn set_priority(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<SetPriorityRequest>,
) -> Result<Json<Ticket>, ApiError> {
    let (task, from) = state
        .tasks
        .set_priority(&id, req.priority, &principal.id)
        .await?;
    if from != task.priority {
        let change = format!(
            "priority {from} -> {} by {}",
            task.priority.as_str(),
            crate::sender::address(&principal.id)
        );
        emit_task_change(
            &state,
            event_kind::TASK_PRIORITY,
            principal.id,
            &task,
            serde_json::json!({"from": from, "to": task.priority}),
            change,
            &[],
        )
        .await;
    }
    Ok(Json(task))
}

async fn set_kind(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<SetKindRequest>,
) -> Result<Json<Ticket>, ApiError> {
    let (task, from) = state.tasks.set_kind(&id, req.kind, &principal.id).await?;
    if from != task.kind {
        let change = format!(
            "kind {from} -> {} by {}",
            task.kind,
            crate::sender::address(&principal.id)
        );
        emit_task_change(
            &state,
            event_kind::TASK_KIND,
            principal.id,
            &task,
            serde_json::json!({"from": from, "to": task.kind}),
            change,
            &[],
        )
        .await;
    }
    Ok(Json(task))
}

async fn set_summary(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SetSummaryRequest>,
) -> Result<Json<Ticket>, ApiError> {
    Ok(Json(state.tasks.set_summary(&id, &req.text).await?))
}

async fn set_impact(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SetImpactRequest>,
) -> Result<Json<Ticket>, ApiError> {
    Ok(Json(state.tasks.set_impact(&id, req.impact).await?))
}

async fn impact_check(
    State(state): State<AppState>,
    Json(req): Json<ImpactCheckRequest>,
) -> Result<Json<ImpactReport>, ApiError> {
    let overlaps = crate::impact::check(&state.tasks.list_tasks(), &req.spec_map);
    let mut opened = Vec::new();
    for o in overlaps
        .iter()
        .filter(|o| o.level == OverlapLevel::Conflict)
    {
        if let Some(c) = state.store.open_conflict(&o.tasks, &o.kind, &o.key).await? {
            announce_conflict(&state, &c).await;
            opened.push(c.id);
        }
    }
    let probes = merge_probes(&state).await;
    Ok(Json(ImpactReport {
        overlaps,
        opened,
        probes,
    }))
}

/// Merges two branches in memory and describes the outcome. A git failure (a branch that
/// doesn't exist) is a bad request.
async fn probe_branches(
    state: &AppState,
    branch: &str,
    against: &str,
) -> Result<ProbeResult, ApiError> {
    use crate::worktree::MergeProbe as P;
    let repo = &state.workspace.repo;
    let (outcome, paths) = match crate::worktree::merge_probe(repo, against, branch)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?
    {
        P::Clean => (ProbeOutcome::Clean, Vec::new()),
        P::Conflicts(p) => (ProbeOutcome::Conflict, p),
        P::Unsupported => (ProbeOutcome::Unsupported, Vec::new()),
    };
    Ok(ProbeResult {
        branch: branch.to_string(),
        against: against.to_string(),
        outcome,
        paths,
    })
}

/// The branch a claimed task's claimant works on.
async fn claimed_branch(state: &AppState, task: &Ticket) -> Option<String> {
    let name = task.claimed_by.as_deref()?.strip_prefix("agent:")?;
    state.store.get_agent(name).await.ok()??.branch
}

/// Probes every claimed task's branch against the integration branch (`conflict`), and each
/// pair of them against each other (`warn`). Clean merges are left out, and a probe that
/// can't run (no such branch) is skipped.
async fn merge_probes(state: &AppState) -> Vec<MergeProbe> {
    let mut claimed = Vec::new();
    for t in state.tasks.list_tasks() {
        if t.state == TicketState::Claimed
            && let Some(b) = claimed_branch(state, &t).await
        {
            claimed.push((t.id, b));
        }
    }
    claimed.sort();
    let mut out = Vec::new();
    for (i, (id, branch)) in claimed.iter().enumerate() {
        if let Ok(r) = probe_branches(state, branch, &state.integration).await
            && r.outcome != ProbeOutcome::Clean
        {
            out.push(MergeProbe {
                level: OverlapLevel::Conflict,
                tasks: vec![id.clone()],
                result: r,
            });
        }
        for (other_id, other) in &claimed[i + 1..] {
            if let Ok(r) = probe_branches(state, branch, other).await
                && r.outcome == ProbeOutcome::Conflict
            {
                out.push(MergeProbe {
                    level: OverlapLevel::Warn,
                    tasks: vec![id.clone(), other_id.clone()],
                    result: r,
                });
            }
        }
    }
    out
}

/// `bridle probe`: does a task's (or agent's) branch, or a named branch, merge cleanly
/// into the integration branch.
async fn probe(
    State(state): State<AppState>,
    Json(req): Json<ProbeRequest>,
) -> Result<Json<ProbeResult>, ApiError> {
    let branch = match (&req.branch, &req.target) {
        (Some(b), None) => b.clone(),
        (None, Some(t)) => {
            let task = state.tasks.get_task(t);
            let by_task = match &task {
                Some(task) => claimed_branch(&state, task).await,
                None => None,
            };
            match by_task {
                Some(b) => b,
                None => state
                    .store
                    .get_agent(t)
                    .await?
                    .and_then(|a| a.branch)
                    .ok_or_else(|| ApiError::not_found(format!("no branch for {t}")))?,
            }
        }
        _ => return Err(ApiError::bad_request("give exactly one of target, branch")),
    };
    Ok(Json(
        probe_branches(&state, &branch, &state.integration).await?,
    ))
}

/// Injects the conflict into each task's claimant, or the running managers for an
/// unclaimed task, and notes it on both task threads. Best effort: a recipient that
/// can't be reached doesn't fail the check.
async fn announce_conflict(state: &AppState, c: &Conflict) {
    for (i, task_id) in c.tasks.iter().enumerate() {
        let other = &c.tasks[1 - i];
        let body = format!(
            "{}: conflict {} with {other} over {} {}. Settle it with the other task's claimant, \
             then record it: bridle conflict resolve {} --compatible '<why>' | --order A,B | \
             --merge-into <task>",
            task_id, c.id, c.kind, c.key, c.id
        );
        let _ = state
            .tasks
            .note_task(task_id, &"system".to_string(), &body)
            .await;
        let claimant = state.tasks.get_task(task_id).and_then(|t| t.claimed_by);
        let mut to = Vec::new();
        if let Some(name) = claimant.as_deref().and_then(|p| p.strip_prefix("agent:"))
            && let Ok(Some(a)) = state.store.get_agent(name).await
        {
            to.push(a.id);
        } else if let Ok(agents) = state.store.list_agents(false).await {
            to.extend(
                agents
                    .into_iter()
                    .filter(|a| a.role == "manager" && a.state.is_running())
                    .map(|a| a.id),
            );
        }
        for id in to {
            let _ = state
                .manager
                .send(
                    "system".to_string(),
                    ToTarget::Agent(id),
                    MessageKind::Note,
                    body.clone(),
                    When::Now,
                    None,
                )
                .await;
        }
    }
}

async fn alloc_port(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<AllocPortRequest>,
) -> Result<Json<PortAllocation>, ApiError> {
    // An agent owns its ports by stable id, so they're freed when it exits.
    let agent = if principal.kind == PrincipalKind::Agent {
        let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
        match state.store.get_agent(name).await? {
            Some(a) => a.id,
            None => principal.id.clone(),
        }
    } else {
        principal.id.clone()
    };
    let task = state
        .tasks
        .list_tasks()
        .into_iter()
        .find(|t| t.claimed_by.as_deref() == Some(principal.id.as_str()))
        .map(|t| t.id);
    let p = crate::ports::alloc(&state.store, &state.ports, agent, task, req.pid, req.label)
        .await?
        .ok_or_else(|| {
            ApiError::from(StoreError::Conflict(format!(
                "no free port in {}-{}",
                state.ports.range.0, state.ports.range.1
            )))
        })?;
    Ok(Json(p))
}

async fn list_ports(State(state): State<AppState>) -> Result<Json<Vec<PortAllocation>>, ApiError> {
    Ok(Json(state.store.list_ports().await?))
}

async fn release_port(
    State(state): State<AppState>,
    Path(port): Path<u16>,
) -> Result<Json<PortAllocation>, ApiError> {
    state
        .store
        .release_port(port)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("port {port} is not allocated")))
}

async fn list_conflicts(State(state): State<AppState>) -> Result<Json<Vec<Conflict>>, ApiError> {
    Ok(Json(state.store.list_conflicts().await?))
}

async fn resolve_conflict(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<ResolveConflictRequest>,
) -> Result<Json<Conflict>, ApiError> {
    let c = state
        .store
        .get_conflict(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such conflict: {id}")))?;
    if c.state != "open" {
        return Err(ApiError::from(StoreError::Conflict(format!(
            "conflict {id} is already resolved"
        ))));
    }
    let in_pair = |t: &str| c.tasks.iter().any(|x| x == t);
    let resolution = match (&req.compatible, &req.order, &req.merge_into) {
        (Some(why), None, None) if !why.trim().is_empty() => format!("compatible: {why}"),
        (None, Some([a, b]), None) => {
            if !in_pair(a) || !in_pair(b) || a == b {
                return Err(ApiError::bad_request(format!(
                    "--order must name the conflict's two tasks: {}, {}",
                    c.tasks[0], c.tasks[1]
                )));
            }
            state.tasks.add_edge(a, b, EdgeKind::Blocks).await?;
            format!("order: {a} blocks {b}")
        }
        (None, None, Some(t)) => {
            if !in_pair(t) {
                return Err(ApiError::bad_request(format!(
                    "--merge-into must be one of {}, {}",
                    c.tasks[0], c.tasks[1]
                )));
            }
            format!("merge-into: {t}")
        }
        _ => {
            return Err(ApiError::bad_request(
                "give exactly one of compatible (with a reason), order, merge_into",
            ));
        }
    };
    state.store.resolve_conflict(&id, &resolution).await?;
    for t in &c.tasks {
        let _ = state
            .tasks
            .note_task(
                t,
                &principal.id,
                &format!("conflict {id} resolved, {resolution}"),
            )
            .await;
    }
    let c = state
        .store
        .get_conflict(&id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no such conflict: {id}")))?;
    Ok(Json(c))
}

async fn done_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<DoneTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    let branch = req
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty());
    // Landing removes the branch's agents, worktree and branch, so refuse
    // before recording anything unless the work really is on the integration
    // branch.
    if branch.is_some() {
        let commit = req.commit.trim();
        if !crate::worktree::is_on_head(&state.workspace.repo, commit)
            .await
            .map_err(SupervisorError::from)?
        {
            return Err(TicketError::Conflict(format!(
                "commit {commit} is not on the integration branch; land it before marking the task done"
            ))
            .into());
        }
    }
    require_incident_owner(&state, &principal, &id)?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let claimant = state.tasks.get_task(&id).and_then(|t| t.claimed_by);
    let was_active = state
        .tasks
        .get_task(&id)
        .is_some_and(|t| t.state == bridle_api::types::TicketState::Planned);
    let mut task = state
        .tasks
        .done_task(&id, &req.commit, req.branch.as_deref(), &principal.id)
        .await?;
    if task.kind == bridle_api::types::TicketKind::Incident {
        let resolution = req.resolution.as_deref().map(str::trim).unwrap_or("");
        if !resolution.is_empty() {
            task = state
                .tasks
                .note_task(&id, &principal.id, &format!("resolution: {resolution}"))
                .await?;
        }
        if was_active {
            let line = if resolution.is_empty() {
                task.title.as_str()
            } else {
                resolution
            };
            state.manager.incident_resolved(&task, line).await;
        }
    }
    if task.commit.is_some() {
        notify_main_moved(&state, &task, claimant.as_deref(), branch).await;
    }
    if task.kind == bridle_api::types::TicketKind::ArchRevision {
        open_reevaluate_tasks(&state, &task).await;
    }
    // Integrating resolves the ticket's file in the same step (br-ggnp); never fatal.
    let repo = state.workspace.repo.clone();
    let tid = id.clone();
    let moved =
        tokio::task::spawn_blocking(move || crate::ticket_file::resolve_and_commit(&repo, &tid))
            .await;
    match moved {
        Ok(Ok(Some(note))) => task = state.tasks.note_task(&id, &principal.id, &note).await?,
        Ok(Ok(None)) => {}
        Ok(Err(e)) => {
            let note = format!("could not resolve the ticket file: {e:#}");
            task = state.tasks.note_task(&id, &principal.id, &note).await?;
        }
        Err(e) => tracing::warn!("resolving the ticket file of {id}: {e}"),
    }
    if let Some(branch) = branch {
        let report = clean_up_landed_branch(&state, &task, branch, &principal).await;
        task = state.tasks.note_task(&id, &principal.id, &report).await?;
    }
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

/// `bridle push`: `git push origin <integration>` in the project clone. A rejected push is
/// recorded (`push.failed`) and sent to the orchestrator and the human, so it never depends on
/// the pushing agent's own report (ticket 8umh).
async fn push_integration(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<bridle_api::types::PushResult>, ApiError> {
    let allowed = match principal.kind {
        PrincipalKind::Human => true,
        PrincipalKind::Agent => {
            let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
            state
                .store
                .get_agent(name)
                .await?
                .map(|a| a.role)
                .as_deref()
                == Some("manager")
        }
        _ => principal.id == crate::wake::ORCHESTRATOR,
    };
    if !allowed {
        return Err(ApiError::forbidden(
            "only the human, the orchestrator and managers can push",
        ));
    }
    let out = tokio::process::Command::new("git")
        .arg("-C")
        .arg(&state.workspace.repo)
        .args(["push", "origin", &state.integration])
        .output()
        .await
        .map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "push_failed",
                format!("running git push: {e}"),
            )
        })?;
    if out.status.success() {
        return Ok(Json(bridle_api::types::PushResult {
            branch: state.integration.clone(),
        }));
    }
    // The same commits may already be on origin (another pusher won the race): not a failure.
    if crate::autopush::origin_has_local(&state.workspace.repo, &state.integration).await {
        tracing::debug!(branch = %state.integration, "push rejected but origin already has the commits");
        return Ok(Json(bridle_api::types::PushResult {
            branch: state.integration.clone(),
        }));
    }
    let first = crate::autopush::first_line(&out.stderr);
    let body = format!(
        "Push of {} to origin failed ({}): {first}. The landing is on the local branch only; \
         find out why before landing more.",
        state.integration, state.project
    );
    crate::autopush::report_failure(
        &state.emitter,
        &state.manager,
        principal.id.clone(),
        &state.project,
        &state.integration,
        &first,
        body,
    )
    .await;
    Err(ApiError::new(
        StatusCode::CONFLICT,
        "push_failed",
        format!("git push origin {}: {first}", state.integration),
    ))
}

/// `bridle land`: merge the task's branch in the integration worktree, check it, move the
/// integration branch, then mark the task done. Anything that stops the landing leaves the
/// integration branch and the task untouched.
///
/// A postponement covers the land it was set for: it ends with the land, so a manager that
/// postpones before every land cannot keep a pending self-upgrade out indefinitely (br-2yxm).
async fn land_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<bridle_api::types::LandRequest>,
) -> Result<Json<bridle_api::types::LandResult>, ApiError> {
    let manager = state.manager.clone();
    let out = land_task_inner(state, principal, id, req).await;
    manager.end_postponement();
    out
}

async fn land_task_inner(
    state: AppState,
    principal: Principal,
    id: String,
    req: bridle_api::types::LandRequest,
) -> Result<Json<bridle_api::types::LandResult>, ApiError> {
    let task = state
        .tasks
        .get_task(&id)
        .ok_or_else(|| ApiError::not_found(format!("no such task: {id}")))?;
    // A land retried after a drain cut the first reply (br-8swr) finds the ticket integrated:
    // report the commit it landed as, instead of failing on "nothing to commit".
    if task.state == TicketState::Integrated
        && let Some(commit) = task.commit.clone()
    {
        let merged = match req
            .branch
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty())
        {
            Some(b) => crate::worktree::is_merged(&state.workspace.repo, b)
                .await
                .unwrap_or(false),
            None => true,
        };
        if merged {
            return Ok(Json(bridle_api::types::LandResult {
                task,
                commit,
                notes: vec!["already integrated: nothing landed this time".to_string()],
            }));
        }
    }
    // Landing ends by marking the ticket done, so a caller who may not change an incident is
    // refused here: never land and then refuse (br-euka).
    require_incident_owner(&state, &principal, &id).map_err(|_| {
        ApiError::forbidden(format!(
            "{id} is an incident and only the human or external:orchestrator may change its \
             state, so nothing was landed; {}",
            crate::tasks::INCIDENT_HINT
        ))
    })?;
    let branch = match req
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
    {
        Some(b) => b.to_string(),
        None => match task
            .branch
            .clone()
            .filter(|_| task.state == TicketState::Built)
        {
            Some(b) => Some(b),
            None => match claimed_branch(&state, &task).await {
                Some(b) => Some(b),
                // Whatever branch the ticket last recorded (br-3stk), e.g. after the claim ended.
                None => task.branch.clone(),
            },
        }
        .ok_or_else(|| ApiError::bad_request(format!("no branch for {id}; pass --branch")))?,
    };
    let Some(land_hold) = state.lands.begin(&id) else {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "draining",
            "not landing: the daemon is about to restart; retry once it has restarted",
        ));
    };
    let one_at_a_time = state.landing.clone().lock_owned().await;
    let emit = |kind: &'static str, data: serde_json::Value| {
        let emitter = state.emitter.clone();
        let actor = principal.id.clone();
        async move {
            let _ = emitter.emit(kind, actor, None, data).await;
        }
    };
    emit(
        event_kind::INTEGRATE_STARTED,
        serde_json::json!({"task": id, "branch": branch}),
    )
    .await;
    let check = req
        .check_cmd
        .as_deref()
        .or(state.integration_check.as_deref());
    let landed = crate::integrator::land(&crate::integrator::LandInput {
        repo: &state.workspace.repo,
        dir: state.workspace.workspace.join("integration"),
        integration: &state.integration,
        branch: &branch,
        task: &id,
        title: &task.title,
        summary: task.summary.as_deref(),
        is_arch_revision: task.kind == bridle_api::types::TicketKind::ArchRevision,
        changelog_exempt: matches!(
            task.kind,
            bridle_api::types::TicketKind::Question
                | bridle_api::types::TicketKind::Research
                | bridle_api::types::TicketKind::Explore
                | bridle_api::types::TicketKind::Incident
        ),
        check,
        checked_commit: req.checked_commit.as_deref(),
        check_skip_paths: &state.check_skip_paths,
        setup: state.check_setup.as_ref().map(|(c, t)| (c.as_str(), *t)),
        check_pgid: Some(land_hold.pgid()),
    })
    .await;
    let landed = match landed {
        Ok(l) => l,
        Err(e) => {
            emit(
                event_kind::INTEGRATE_FINISHED,
                serde_json::json!({"task": id, "branch": branch, "ok": false, "error": e.to_string()}),
            )
            .await;
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "land_failed",
                e.to_string(),
            ));
        }
    };
    emit(
        event_kind::INTEGRATE_FINISHED,
        serde_json::json!({"task": id, "branch": branch, "ok": true, "commit": landed.commit}),
    )
    .await;
    state.warm_build.prune_after_land().await;
    drop(one_at_a_time);
    state.warm_build.trigger();
    let Json(task) = done_task(
        State(state),
        Extension(principal),
        Path(id),
        Json(DoneTicketRequest {
            commit: landed.commit.clone(),
            branch: Some(branch),
            ..Default::default()
        }),
    )
    .await?;
    Ok(Json(bridle_api::types::LandResult {
        task,
        commit: landed.commit,
        notes: landed.notes,
    }))
}

/// After an `arch-revision` lands, opens one `re-evaluate` task per capability with suspect
/// requirements (once per arch task and capability) and tells the manager. Failures only log:
/// the landing itself has succeeded.
async fn open_reevaluate_tasks(state: &AppState, arch: &Ticket) {
    let repo = state.workspace.repo.clone();
    let suspects =
        match tokio::task::spawn_blocking(move || crate::reevaluate::suspects_by_capability(&repo))
            .await
        {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                tracing::warn!(task = %arch.id, "re-evaluate: {e}");
                return;
            }
            Err(_) => return,
        };
    let existing: std::collections::HashSet<String> = state
        .tasks
        .list_tasks()
        .into_iter()
        .filter(|t| t.kind == bridle_api::types::TicketKind::ReEvaluate)
        .map(|t| t.title)
        .collect();
    let mut opened = Vec::new();
    for (cap, ids) in suspects {
        let title = crate::reevaluate::title(&cap, &arch.id);
        if existing.contains(&title) {
            continue;
        }
        match state
            .tasks
            .new_task_by(
                &title,
                bridle_api::types::TicketKind::ReEvaluate,
                crate::reevaluate::body(&ids),
                Vec::new(),
                None,
                "bridle",
            )
            .await
        {
            Ok(t) => opened.push(t.id),
            Err(e) => tracing::warn!(task = %arch.id, "re-evaluate: {e}"),
        }
    }
    if opened.is_empty() {
        return;
    }
    let manager = match state.store.list_agents(false).await {
        Ok(agents) => agents
            .into_iter()
            .find(|a| a.role == "manager" && a.state.is_running()),
        Err(_) => None,
    };
    let to = manager.map_or(ToTarget::Human, |a| ToTarget::Agent(a.id));
    let _ = state
        .manager
        .send(
            "system".to_string(),
            to,
            bridle_api::types::MessageKind::Note,
            format!(
                "arch-revision {} landed with suspect requirements; opened re-evaluate tasks: {}",
                arch.id,
                opened.join(", ")
            ),
            bridle_api::types::When::Now,
            None,
        )
        .await;
}

/// Tells the other running workers that a landing moved the integration
/// branch: those holding a claim or working on a branch, not the agent whose
/// task landed. A git failure just drops the file list.
async fn notify_main_moved(
    state: &AppState,
    task: &Ticket,
    claimant: Option<&str>,
    landed_branch: Option<&str>,
) {
    let Ok(agents) = state.store.list_agents(false).await else {
        return;
    };
    let claims: Vec<String> = state
        .tasks
        .list_tasks()
        .into_iter()
        .filter_map(|t| t.claimed_by)
        .collect();
    let recipients: Vec<&bridle_api::types::Agent> = agents
        .iter()
        .filter(|a| a.role == crate::supervisor::WORKER_ROLE && a.state.is_running())
        .filter(|a| {
            let principal = format!("agent:{}", a.name);
            let lander = claimant == Some(principal.as_str())
                || (landed_branch.is_some() && a.branch.as_deref() == landed_branch);
            let busy = a.branch.is_some() || claims.contains(&principal);
            busy && !lander
        })
        .collect();
    if recipients.is_empty() {
        return;
    }
    let sha = task.commit.as_deref().unwrap_or_default();
    let changed = crate::worktree::changed_files(&state.workspace.repo, sha).await;
    let files = match &changed {
        Ok(f) => {
            let mut shown = f.iter().take(15).cloned().collect::<Vec<_>>().join(", ");
            if f.len() > 15 {
                shown.push_str(&format!(", +{} more", f.len() - 15));
            }
            format!("; files changed: {shown}")
        }
        Err(_) => String::new(),
    };
    let landing = format!("task {} ({}) landed at {sha}{files}", task.id, task.title);
    // Agents whose declared impact overlaps the landing get told what, so they re-read
    // before building on stale text; the rest keep the generic notice.
    let changed = changed.unwrap_or_default();
    let ids = landed_spec_ids(&state.workspace.repo, sha, &changed).await;
    let mut by_claimant: std::collections::HashMap<String, bridle_api::types::Impact> =
        std::collections::HashMap::new();
    for t in state.tasks.list_tasks() {
        if let (Some(c), bridle_api::types::TicketState::Claimed) = (t.claimed_by.clone(), t.state)
        {
            by_claimant.insert(c, t.impact);
        }
    }
    let recipients = recipients
        .into_iter()
        .map(|a| {
            let overlap = by_claimant
                .get(&format!("agent:{}", a.name))
                .and_then(|i| crate::impact::landing_overlap(i, &ids, &changed));
            let landing = match overlap {
                Some(o) => format!("{landing}; spec changed under you: {o}"),
                None => landing.clone(),
            };
            (a.id.clone(), landing)
        })
        .collect();
    state.manager.note_main_moved(recipients).await;
}

/// Spec ids whose text the landed commit changed, from the `design/specs` files it touched.
async fn landed_spec_ids(
    repo: &std::path::Path,
    sha: &str,
    changed: &[String],
) -> std::collections::BTreeSet<String> {
    let mut ids = std::collections::BTreeSet::new();
    for f in changed
        .iter()
        .filter(|f| f.starts_with("design/specs/") && f.ends_with(".md"))
    {
        let show =
            |rev: String| async move { crate::worktree::run_git(repo, &["show", &rev]).await.ok() };
        let new = show(format!("{sha}:{f}")).await;
        let old = show(format!("{sha}^:{f}")).await;
        ids.extend(crate::impact::changed_spec_ids(
            old.as_deref(),
            new.as_deref(),
        ));
    }
    ids
}

/// Removes every agent on `branch` (stopping any still running), their
/// worktree and the branch itself, and reports what happened for the task's
/// thread. One failure is recorded and doesn't stop the rest. An agent that
/// still holds other work is kept (and so is the branch it has checked out),
/// and the manager is told once.
async fn clean_up_landed_branch(
    state: &AppState,
    task: &Ticket,
    branch: &str,
    principal: &Principal,
) -> String {
    let mut removed = Vec::new();
    let mut failed = Vec::new();
    let mut kept = Vec::new();
    match state.store.list_agents(true).await {
        Ok(agents) => {
            for agent in agents
                .into_iter()
                .filter(|a| a.branch.as_deref() == Some(branch))
            {
                if let Some(why) = still_holds_work(state, &agent, branch).await {
                    kept.push(format!("agent {} ({why})", agent.name));
                    continue;
                }
                // Forced: the work is on the integration branch, so what's
                // left in the worktree is scratch.
                match state
                    .manager
                    .remove(&agent.id, true, false, principal)
                    .await
                {
                    Ok(()) => removed.push(format!("agent {}", agent.name)),
                    Err(e) => failed.push(format!("agent {}: {e}", agent.name)),
                }
            }
        }
        Err(e) => failed.push(format!("listing agents: {e}")),
    }
    let repo = &state.workspace.repo;
    // Before the local branch goes: the "work is on the integration branch" check reads it.
    // A failure (no remote, no permission) is logged and never fails the cleanup.
    match crate::worktree::delete_remote_branch(repo, branch).await {
        Ok(true) => removed.push(format!("origin branch {branch}")),
        Ok(false) => {}
        Err(e) => tracing::warn!(branch, "cleanup: deleting the branch on origin failed: {e}"),
    }
    if kept.is_empty()
        && crate::worktree::branch_exists(repo, branch)
            .await
            .unwrap_or(false)
    {
        match crate::worktree::delete_branch(repo, branch, true).await {
            Ok(()) => removed.push(format!("branch {branch}")),
            Err(e) => failed.push(format!("branch {branch}: {e}")),
        }
    }
    let mut report = format!("cleanup: removed {}", list_or_none(&removed));
    if !kept.is_empty() {
        report.push_str(&format!("; kept {}", kept.join("; ")));
        tell_manager_worker_kept(state, task, &kept).await;
    }
    if !failed.is_empty() {
        report.push_str(&format!("; failed: {}", failed.join("; ")));
    }
    report
}

/// Why `agent` must outlive its landed `branch`: uncommitted changes, another branch with
/// work not yet on the integration branch, another claimed task, or a background job still
/// running under it. `None` when it holds nothing else.
async fn still_holds_work(
    state: &AppState,
    agent: &bridle_api::types::Agent,
    branch: &str,
) -> Option<String> {
    let principal = format!("agent:{}", agent.name);
    if let Some(other) = state.tasks.list_tasks().into_iter().find(|t| {
        t.state == bridle_api::types::TicketState::Claimed
            && t.claimed_by.as_deref() == Some(principal.as_str())
    }) {
        return Some(format!("claimed task {}", other.id));
    }
    let wt = std::path::PathBuf::from(agent.worktree.as_deref()?);
    if !wt.exists() {
        return None;
    }
    if crate::worktree::is_dirty(&wt).await.unwrap_or(false) {
        return Some("uncommitted changes".to_string());
    }
    let repo = &state.workspace.repo;
    if let Ok(Some(other)) = crate::worktree::checked_out_branch(&wt).await
        && other != branch
        && !crate::worktree::is_merged(repo, &other)
            .await
            .unwrap_or(true)
    {
        return Some(format!("unmerged branch {other}"));
    }
    if let Some(pid) = agent.pid {
        let held = crate::worktree::open_file_pids(&wt).await;
        let jobs = tokio::task::spawn_blocking(move || {
            let snap = crate::containment::snapshot().unwrap_or_default();
            crate::containment::descendants(pid, &snap)
                .into_iter()
                .find(|p| held.contains(&p.pid))
        })
        .await
        .ok()
        .flatten();
        if let Some(job) = jobs {
            return Some(format!("background job pid {}", job.pid));
        }
    }
    None
}

async fn tell_manager_worker_kept(state: &AppState, task: &Ticket, kept: &[String]) {
    let manager = match state.store.list_agents(false).await {
        Ok(agents) => agents
            .into_iter()
            .find(|a| a.role == "manager" && a.state.is_running()),
        Err(_) => None,
    };
    let to = manager.map_or(ToTarget::Human, |a| ToTarget::Agent(a.id));
    let _ = state
        .manager
        .send(
            "system".to_string(),
            to,
            bridle_api::types::MessageKind::Note,
            format!(
                "{} ({}) landed; cleanup kept {} because it still holds other work",
                task.id,
                task.title,
                kept.join("; ")
            ),
            bridle_api::types::When::Now,
            None,
        )
        .await;
}

fn list_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "nothing".to_string()
    } else {
        items.join(", ")
    }
}

/// `planned` -> `held` (stx8). The state change is the usual `task.state` event.
async fn hold_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<bridle_api::types::HoldTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_not_worker(&state, &principal).await?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state
        .tasks
        .hold_task(&id, &req.reason, req.until.as_deref(), &principal.id)
        .await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

async fn unhold_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_not_worker(&state, &principal).await?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.unhold_task(&id, &principal.id).await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

/// `claimed` or `planned` -> `built`: the claiming worker for its own task, a non-worker for
/// anything.
async fn built_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<bridle_api::types::BuiltTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_incident_owner(&state, &principal, &id).map_err(|_| {
        ApiError::forbidden(format!(
            "{id} is an incident, which is not built; {}",
            crate::tasks::INCIDENT_HINT
        ))
    })?;
    let before = state.tasks.get_task(&id);
    let own_claim = before
        .as_ref()
        .is_some_and(|t| t.claimed_by.as_deref() == Some(principal.id.as_str()));
    if !own_claim {
        require_not_worker(&state, &principal)
            .await
            .map_err(|_| ApiError::forbidden("ticket is not claimed by you"))?;
    }
    let from = before.map(|t| t.state);
    let task = state
        .tasks
        .built_task(&id, &req.branch, &req.commit, &principal.id)
        .await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

/// A stage writer's branch, checked and merged to the integration branch; only then does the
/// thread hear the stage is written (br-upxq). Done state and the row are left alone.
async fn stage_land(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<bridle_api::types::StageLandRequest>,
) -> Result<Json<bridle_api::types::StageLandResult>, ApiError> {
    require_not_visitor(&principal)?;
    if state.tasks.get_task(&id).is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            format!("no such ticket: {id}"),
        ));
    }
    let _one_at_a_time = state.landing.clone().lock_owned().await;
    let commit = crate::stage_land::land(
        &state.workspace.repo,
        &state.integration,
        &req.branch,
        &req.file,
        &req.stage,
    )
    .await
    .map_err(|e| ApiError::new(StatusCode::CONFLICT, "stage_land_failed", e))?;
    let note = format!("{} (on {} at {commit})", req.note, state.integration);
    let task = state.tasks.note_task(&id, &principal.id, &note).await?;
    emit_comment(&state, principal.id, &task, &note, &[]).await;
    Ok(Json(bridle_api::types::StageLandResult { commit }))
}

async fn send_back_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<bridle_api::types::SendBackTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    require_not_worker(&state, &principal).await?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state
        .tasks
        .send_back_task(&id, &req.reason, &principal.id)
        .await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

async fn reopen_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    require_incident_owner(&state, &principal, &id)?;
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.reopen_task(&id, &principal.id).await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

/// How much of a comment or question a change line carries.
const CHANGE_EXCERPT_CHARS: usize = 200;

/// `text` on one line, cut to [`CHANGE_EXCERPT_CHARS`].
pub(crate) fn excerpt(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(CHANGE_EXCERPT_CHARS) {
        Some((end, _)) => format!("{}…", &flat[..end]),
        None => flat,
    }
}

/// Records a change to `task` as an event and tells each of its watchers (never the actor)
/// with one `task_update` message: `change` is the whole line after the task's id and title.
/// `extra` joins `{"task": id}` in the event payload; `told` already got this change another
/// way (a question's pointer) and are skipped.
async fn emit_task_change(
    state: &AppState,
    kind: &str,
    actor: PrincipalId,
    task: &Ticket,
    extra: serde_json::Value,
    change: String,
    told: &[ToTarget],
) {
    let mut data = serde_json::json!({"task": task.id});
    if let (Some(d), serde_json::Value::Object(x)) = (data.as_object_mut(), extra) {
        d.extend(x);
    }
    let _ = state.emitter.emit(kind, actor.clone(), None, data).await;
    let line = format!("{} ({}): {change}", task.id, task.title);
    for watcher in crate::tasks::notified_of(task)
        .into_iter()
        .filter(|w| *w != actor && *w != crate::sender::watcher_id(&actor))
    {
        match send_to_remote_watcher(state, &actor, &watcher, &line).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(task = %task.id, %watcher, "task update not queued: {}", e.message);
                continue;
            }
        }
        match target_for_principal(state, &watcher).await {
            Ok(Some(target)) if told.contains(&target) => {}
            Ok(Some(target)) => {
                if let Err(e) =
                    send_notice(state, &actor, target, MessageKind::TaskUpdate, &line).await
                {
                    tracing::warn!(task = %task.id, %watcher, "task update not sent: {}", e.message);
                }
            }
            Ok(None) => {}
            Err(_) => {
                tracing::warn!(task = %task.id, %watcher, "task update: recipient lookup failed")
            }
        }
    }
}

async fn emit_state_change(
    state: &AppState,
    actor: PrincipalId,
    task: &Ticket,
    from: Option<bridle_api::types::TicketState>,
) {
    let change = match from {
        Some(f) => format!(
            "{f} -> {} by {}",
            task.state,
            crate::sender::address(&actor)
        ),
        None => format!("now {} by {}", task.state, crate::sender::address(&actor)),
    };
    emit_task_change(
        state,
        event_kind::TASK_STATE,
        actor,
        task,
        serde_json::json!({"from": from, "to": task.state}),
        change,
        &[],
    )
    .await;
}

/// `told` already get a pointer to this comment (`send --task`).
async fn emit_comment(
    state: &AppState,
    actor: PrincipalId,
    task: &Ticket,
    body: &str,
    told: &[ToTarget],
) {
    let change = format!(
        "comment by {}: {}",
        crate::sender::address(&actor),
        excerpt(body)
    );
    let mut told = told.to_vec();
    told.extend(send_mentions(state, &actor, task, body, &told).await);
    let told = &told[..];
    // The claimant is told like a watcher (a send-back comment must reach the worker doing the
    // task); `emit_task_change` skips the author and `told`, so there is one message each.
    let mut notified = task.clone();
    if let Some(claimant) = &task.claimed_by
        && !notified.watchers.contains(claimant)
    {
        notified.watchers.push(claimant.clone());
    }
    emit_task_change(
        state,
        event_kind::TASK_NOTE_ADDED,
        actor,
        &notified,
        serde_json::json!({"text": body}),
        change,
        told,
    )
    .await;
}

/// Tells each agent or role `body` mentions with `@name` (br-4cgx) and returns who was told, so
/// the watcher notice skips them: the mention is the more explicit message. A name that resolves
/// to nobody is reported back to the author.
async fn send_mentions(
    state: &AppState,
    actor: &PrincipalId,
    task: &Ticket,
    body: &str,
    already: &[ToTarget],
) -> Vec<ToTarget> {
    let author = target_for_principal(state, actor).await.ok().flatten();
    let here = format!("{} ({})", task.id, task.title);
    let link =
        crate::mentions::link_for(std::path::Path::new(&state.repo), &state.project, &task.id);
    let (told, unknown) = crate::mentions::send(
        &state.store,
        &state.manager,
        Some(&state.outbox),
        actor,
        author.as_ref(),
        &here,
        link.as_deref(),
        body,
        already,
    )
    .await;
    if let Some(author) = author {
        crate::mentions::report_unknown(&state.manager, actor, author, &here, &unknown).await;
    }
    told
}

/// Sends the recipients of a question or answer a short pointer to the task
/// thread, which stays the record.
async fn send_task_pointer(
    state: &AppState,
    from: &PrincipalId,
    targets: Vec<ToTarget>,
    kind: MessageKind,
    task_id: &str,
    what: &str,
    body: &str,
) -> Result<(), ApiError> {
    let first = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let pointer = format!("{task_id}: {what}\n{first}");
    for target in targets {
        send_notice(state, from, target, kind, &pointer).await?;
    }
    Ok(())
}

/// One notice from `actor` to a recipient on this daemon, forwarded to the project it listens
/// on where that is another one (a visitor, the orchestrator).
async fn send_notice(
    state: &AppState,
    actor: &str,
    target: ToTarget,
    kind: MessageKind,
    body: &str,
) -> Result<(), ApiError> {
    let from_project = crate::sender::project(actor);
    let req = (&kind, body, When::default(), &None);
    match forward_to_home(state, actor, &from_project, &target, req).await {
        Ok(Some(_)) => return Ok(()),
        Ok(None) => {}
        Err(e) => tracing::warn!(error = e.message, "notice not forwarded: keeping it here"),
    }
    state
        .manager
        .send_from(
            actor.to_string(),
            from_project,
            target,
            kind,
            body.to_string(),
            When::default(),
            None,
        )
        .await?;
    Ok(())
}

/// The delivery target for a principal id, or `None` when it is an agent that
/// no longer exists.
async fn target_for_principal(state: &AppState, id: &str) -> Result<Option<ToTarget>, ApiError> {
    if id == "human" {
        return Ok(Some(ToTarget::Human));
    }
    if id.starts_with("external:") || id.starts_with("human@") {
        return Ok(Some(ToTarget::External(id.to_string())));
    }
    let name = id.strip_prefix("agent:").unwrap_or(id);
    Ok(state
        .store
        .get_agent(name)
        .await?
        .map(|a| ToTarget::Agent(a.id)))
}

async fn ask_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<AskQuestionRequest>,
) -> Result<Json<Ticket>, ApiError> {
    // Resolved before the question is recorded, so a bad `--to` leaves no
    // open question behind. The default is the caller's spawner (an agent
    // caller) or the human.
    let mut remote = None;
    let targets = match req.to.as_deref() {
        Some(to) => match crate::address::resolve(&state, to).await?.dest {
            crate::address::Dest::Here(to) => {
                crate::address::check_local(&state, &to).await?;
                resolve_targets(&state, &to).await?
            }
            crate::address::Dest::There { project, to } => {
                remote = Some((project, to));
                Vec::new()
            }
        },
        None => {
            let spawner = match principal.kind {
                PrincipalKind::Agent => {
                    let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
                    state.store.get_agent(name).await?.map(|a| a.created_by)
                }
                _ => None,
            };
            let target = match spawner {
                Some(s) => target_for_principal(&state, &s).await?,
                None => None,
            };
            vec![target.unwrap_or(ToTarget::Human)]
        }
    };
    let task = state
        .tasks
        .ask_question(&id, &principal.id, &req.body)
        .await?;
    emit_task_change(
        &state,
        event_kind::TASK_QUESTION_ASKED,
        principal.id.clone(),
        &task,
        serde_json::json!({"text": req.body}),
        format!(
            "question asked by {}: {}",
            crate::sender::address(&principal.id),
            excerpt(&req.body)
        ),
        &targets,
    )
    .await;
    send_task_pointer(
        &state,
        &principal.id,
        targets,
        MessageKind::Question,
        &task.id,
        "question asked",
        &req.body,
    )
    .await?;
    if let Some((project, to)) = remote {
        let from = format!("{}@{}", principal.id, state.outbox.machine_name());
        let first = req
            .body
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        let pointer = format!("{}: question asked\n{first}", task.id);
        let msg = (
            MessageKind::Question,
            pointer.as_str(),
            Default::default(),
            None,
        );
        let from_project = crate::sender::project(&principal.id);
        enqueue_to_home(&state, &project, &from, &to, from_project, msg).await?;
    }
    Ok(Json(task))
}

async fn answer_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<AnswerQuestionRequest>,
) -> Result<Json<Ticket>, ApiError> {
    let asker = state.tasks.get_task(&id).and_then(|t| {
        t.thread
            .iter()
            .rev()
            .find(|e| e.kind == ThreadEntryKind::Question)
            .map(|e| (e.from.clone(), e.from_project.clone()))
    });
    let asker = asker.filter(|(a, p)| *a != principal.id || *p != crate::sender::foreign(a));
    // An asker on another project is answered there; as a watcher it gets the change line.
    let mut remote_asker = None;
    let asker_target = match asker {
        Some((asker, Some(project))) if state.outbox.check_destination(&project).is_ok() => {
            remote_asker = Some((asker, project));
            None
        }
        Some((asker, _)) => target_for_principal(&state, &asker).await?,
        None => None,
    };
    let task = state
        .tasks
        .answer_question(&id, &principal.id, &req.body)
        .await?;
    let asker_target: Vec<ToTarget> = asker_target.into_iter().collect();
    emit_task_change(
        &state,
        event_kind::TASK_QUESTION_ANSWERED,
        principal.id.clone(),
        &task,
        serde_json::json!({"text": req.body}),
        format!(
            "question answered by {}: {}",
            crate::sender::address(&principal.id),
            excerpt(&req.body)
        ),
        &asker_target,
    )
    .await;
    if let Some(target) = asker_target.into_iter().next() {
        send_task_pointer(
            &state,
            &principal.id,
            vec![target],
            MessageKind::Answer,
            &task.id,
            "question answered",
            &req.body,
        )
        .await?;
    }
    if let Some((asker, project)) = remote_asker {
        let watcher = format!("{REMOTE_WATCHER}{asker}@{project}");
        if !task.watchers.contains(&watcher) {
            let first = req.body.lines().find(|l| !l.trim().is_empty());
            let line = format!("{}: question answered\n{}", task.id, first.unwrap_or(""));
            send_to_remote_watcher(&state, &principal.id, &watcher, &line).await?;
        }
    }
    Ok(Json(task))
}

/// Sets the mark that skips the settle period, the only way past it (br-xn6x). It stands for
/// the human's say-so: the orchestrator and PM set it on their behalf, and the thread records
/// who did, with a reason.
async fn hot_fix_urgent_override(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<HotFixOverrideRequest>,
) -> Result<Json<Ticket>, ApiError> {
    if principal.kind != PrincipalKind::Human {
        require_pm_or_human(&state, &principal).await.map_err(|_| {
            ApiError::forbidden(
                "only the human, the orchestrator or the project manager may set the hot fix urgent override",
            )
        })?;
    }
    let task = state
        .tasks
        .mark_hot_fix_urgent_override(&id, &principal.id, &req.reason)
        .await?;
    let _ = state
        .emitter
        .emit(
            event_kind::TASK_SETTLE_SKIPPED,
            principal.id,
            None,
            serde_json::json!({"task": task.id, "reason": req.reason}),
        )
        .await;
    Ok(Json(task))
}

/// Who may record words as the human's, via themselves (br-ggbx): the roles that relay for the
/// human. The human may too (it is their own word).
async fn may_relay_for_human(state: &AppState, principal: &Principal) -> Result<bool, ApiError> {
    let id = principal.id.as_str();
    if id == "human" || id == "external:aide" || id == "external:orchestrator" {
        return Ok(true);
    }
    if id == "external:advisor" || id.starts_with("external:advisor/") {
        return Ok(true);
    }
    if principal.kind != PrincipalKind::Agent {
        return Ok(false);
    }
    let name = id.strip_prefix("agent:").unwrap_or(id);
    let role = state.store.get_agent(name).await?.map(|a| a.role);
    Ok(role.as_deref() == Some("product-manager"))
}

async fn note_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(req): Json<NoteTicketRequest>,
) -> Result<Json<Ticket>, ApiError> {
    if is_visitor(&principal) {
        let own = state
            .tasks
            .get_task(&id)
            .is_some_and(|t| submitter_of(&t) == Some(principal.id.as_str()));
        if !own {
            return Err(ApiError::forbidden(
                "a visitor may only comment on its own submissions",
            ));
        }
    }
    if req.for_human && !may_relay_for_human(&state, &principal).await? {
        return Err(ApiError::forbidden(
            "only an advisor, aide, orchestrator or product manager may record a comment as \
             the human's; workers and designers may not",
        ));
    }
    let task = state
        .tasks
        .note_task_as(&id, &principal.id, &req.body, req.for_human)
        .await?;
    emit_comment(&state, principal.id, &task, &req.body, &[]).await;
    Ok(Json(task))
}

/// A worker sees only the questions on its own claimed task or asked by it, so a
/// resumed worker can't mistake the human's questions for its own work (qdw8).
/// Everyone else sees all of them.
async fn list_open_questions(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<Vec<OpenQuestion>>, ApiError> {
    let mut questions = state.tasks.list_open_questions();
    if principal.kind == PrincipalKind::Agent {
        let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
        let role = state.store.get_agent(name).await?.map(|a| a.role);
        if role.as_deref() == Some("worker") {
            questions.retain(|q| {
                q.asked_by == principal.id
                    || state
                        .tasks
                        .get_task(&q.task_id)
                        .is_some_and(|t| t.claimed_by.as_deref() == Some(principal.id.as_str()))
            });
        }
    }
    Ok(Json(questions))
}

async fn claim_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    require_not_visitor(&principal)?;
    if state.manager.draining() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "not claiming: the daemon is draining for a restart; retry once it has restarted",
        ));
    }
    if state.manager.held() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "not claiming: the project is held for a move (`bridle project drain --undo` lifts it)",
        ));
    }
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.claim_task(&id, &principal.id).await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

async fn watch_task(
    state: State<AppState>,
    principal: Extension<Principal>,
    id: Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    set_watching(state, principal, id, true).await
}

async fn unwatch_task(
    state: State<AppState>,
    principal: Extension<Principal>,
    id: Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    set_watching(state, principal, id, false).await
}

/// The calling principal starts or stops watching the task: recorded in the thread and as an
/// event only when something changed.
async fn set_watching(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    watch: bool,
) -> Result<Json<Ticket>, ApiError> {
    let (task, changed) = state.tasks.set_watching(&id, &principal.id, watch).await?;
    if changed {
        let _ = state
            .emitter
            .emit(
                event_kind::TASK_WATCHING,
                principal.id,
                None,
                serde_json::json!({"task": task.id, "watching": watch}),
            )
            .await;
    }
    Ok(Json(task))
}

async fn release_task(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<Ticket>, ApiError> {
    let from = state.tasks.get_task(&id).map(|t| t.state);
    let task = state.tasks.release_task(&id, &principal.id).await?;
    emit_state_change(&state, principal.id, &task, from).await;
    Ok(Json(task))
}

// ---------- edges ----------

async fn list_edges(State(state): State<AppState>) -> Result<Json<Vec<Edge>>, ApiError> {
    Ok(Json(state.tasks.list_edges()))
}

async fn add_edge(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<NewEdgeRequest>,
) -> Result<Json<Edge>, ApiError> {
    let edge = state.tasks.add_edge(&req.from, &req.to, req.kind).await?;
    let _ = state
        .emitter
        .emit(
            event_kind::EDGE_ADDED,
            principal.id,
            None,
            serde_json::json!({"from": edge.from, "to": edge.to, "kind": edge.kind}),
        )
        .await;
    Ok(Json(edge))
}

async fn remove_edge(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<RemoveEdgeQuery>,
) -> Result<StatusCode, ApiError> {
    state.tasks.remove_edge(&q.from, &q.to, q.kind).await?;
    let _ = state
        .emitter
        .emit(
            event_kind::EDGE_REMOVED,
            principal.id,
            None,
            serde_json::json!({"from": q.from, "to": q.to, "kind": q.kind}),
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- queue ----------

async fn get_queue(State(state): State<AppState>) -> Result<Json<Queue>, ApiError> {
    Ok(Json(Queue {
        tiers: state.tasks.live_queue_tiers(),
    }))
}

async fn set_queue(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<SetQueueRequest>,
) -> Result<Json<Queue>, ApiError> {
    require_pm_or_human(&state, &principal).await?;
    let actor = principal.id.clone();
    let tiers = state.tasks.set_queue(req.tiers, &actor).await?;
    let _ = state
        .emitter
        .emit(
            event_kind::QUEUE_CHANGED,
            actor.clone(),
            None,
            serde_json::json!({"tiers": tiers.len()}),
        )
        .await;
    state.queue_nudge.changed(&actor).await;
    Ok(Json(Queue { tiers }))
}

async fn add_queue_tier(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<AddQueueTierRequest>,
) -> Result<Json<Queue>, ApiError> {
    require_pm_or_human(&state, &principal).await?;
    let actor = principal.id.clone();
    let tiers = state.tasks.add_queue_tier(req.tasks, &actor).await?;
    let _ = state
        .emitter
        .emit(
            event_kind::QUEUE_CHANGED,
            actor.clone(),
            None,
            serde_json::json!({"tiers": tiers.len()}),
        )
        .await;
    state.queue_nudge.changed(&actor).await;
    Ok(Json(Queue { tiers }))
}

async fn record_migration(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<MigrationRecord>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let data = serde_json::to_value(&req).map_err(|e| ApiError::bad_request(e.to_string()))?;
    state
        .emitter
        .emit(
            event_kind::PROJECT_MIGRATED,
            principal.id.clone(),
            None,
            data,
        )
        .await?;
    Ok(Json(serde_json::json!({})))
}

async fn create_token(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<TokenCreateRequest>,
) -> Result<Json<TokenCreated>, ApiError> {
    require_human(&principal)?;
    if req.name.is_empty() || req.name.contains('@') {
        return Err(ApiError::bad_request(
            "a principal name is non-empty and has no '@' (it marks a visitor: --machine)",
        ));
    }
    // A visitor is matched by its full name, so it never equals the daemon's own
    // `external:orchestrator` (wake poll, handovers).
    let name = match req.machine.as_deref() {
        None => req.name.clone(),
        Some(m) if m.is_empty() || m.contains('@') => {
            return Err(ApiError::bad_request("machine is non-empty and has no '@'"));
        }
        Some(m) => format!("{}@{m}", req.name),
    };
    if req.home.as_deref().is_some_and(str::is_empty) {
        return Err(ApiError::bad_request("home is a non-empty project"));
    }
    if let Some(home) = &req.home {
        // Mail for the visitor is forwarded there, so it has to be reachable now.
        state
            .outbox
            .check_destination(home)
            .map_err(ApiError::bad_request)?;
    }
    Ok(Json(
        state
            .store
            .create_external_token(&name, req.home.as_deref())
            .await?,
    ))
}

async fn create_peer_token(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<PeerTokenCreateRequest>,
) -> Result<Json<TokenCreated>, ApiError> {
    require_human(&principal)?;
    if req.machine.is_empty() || req.machine.contains(['@', ':']) {
        return Err(ApiError::bad_request(
            "a machine name is non-empty and has no '@' or ':'",
        ));
    }
    Ok(Json(
        state
            .store
            .create_peer_token(&req.machine, req.replace)
            .await?,
    ))
}

async fn list_tokens(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<Vec<TokenInfo>>, ApiError> {
    require_human(&principal)?;
    Ok(Json(state.store.list_external_tokens().await?))
}

async fn revoke_token(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_human(&principal)?;
    state.store.revoke_external_token(&name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn shutdown(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Result<Json<ShutdownResponse>, ApiError> {
    require_human(&principal)?;
    tracing::warn!(principal = %principal.id, "shutdown requested via POST /v1/shutdown");
    state
        .waiters
        .set_stop_reason(format!("shutting down (requested by {})", principal.id));
    let _ = state.shutdown_tx.send(true);
    Ok(Json(ShutdownResponse {
        stop_limit_secs: (state.stop_grace + std::time::Duration::from_secs(5)).as_secs(),
    }))
}

/// Restart in place, or (`upgrade`) build the newest green commit first and then restart. Only
/// the human and the orchestrator may ask.
/// `POST /v1/project/hold`: start or end the hold on new claims and spawns (`bridle project drain`).
async fn project_hold(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<bridle_api::types::HoldRequest>,
) -> Result<Json<bridle_api::types::HoldRequest>, ApiError> {
    if principal.kind != PrincipalKind::Human && principal.id != crate::wake::ORCHESTRATOR {
        return Err(ApiError::forbidden(
            "only the human or external:orchestrator may hold the project",
        ));
    }
    state
        .store
        .swap_meta(crate::PROJECT_HELD_KEY, if req.on { "1" } else { "0" })
        .await?;
    state.manager.set_held(req.on);
    Ok(Json(req))
}

/// `POST /v1/restart/hold`: `--cancel` ends a pending drain, `--postpone` holds off drains and
/// self-upgrades for a while (a land in progress is not an idle agent: br-8swr). The human, the
/// orchestrator and managers may ask.
async fn restart_hold(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<bridle_api::types::RestartHoldRequest>,
) -> Result<Json<bridle_api::types::RestartHoldResponse>, ApiError> {
    let allowed = match principal.kind {
        PrincipalKind::Human => true,
        PrincipalKind::Agent => {
            let name = principal.id.strip_prefix("agent:").unwrap_or(&principal.id);
            state
                .store
                .get_agent(name)
                .await?
                .map(|a| a.role)
                .as_deref()
                == Some("manager")
        }
        _ => principal.id == crate::wake::ORCHESTRATOR,
    };
    if !allowed {
        return Err(ApiError::forbidden(
            "only the human, the orchestrator and managers may cancel or postpone a restart",
        ));
    }
    let message = match (req.cancel, req.postpone_secs) {
        (true, None) => {
            if !state.manager.draining()
                || state
                    .restart_requested
                    .load(std::sync::atomic::Ordering::SeqCst)
            {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "conflict",
                    "no restart is pending",
                ));
            }
            state.manager.request_cancel_drain();
            "cancelling the pending restart; the daemon keeps running".to_string()
        }
        (false, Some(secs)) => {
            let until = Utc::now() + chrono::Duration::seconds(secs.min(7 * 86_400) as i64);
            state.manager.postpone_until(until).await;
            format!(
                "restarts and self-upgrades postponed until {}",
                until.format("%Y-%m-%d %H:%M UTC")
            )
        }
        _ => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "bad_request",
                "give exactly one of cancel and postpone_secs",
            ));
        }
    };
    tracing::warn!(principal = %principal.id, %message, "restart hold");
    Ok(Json(bridle_api::types::RestartHoldResponse { message }))
}

async fn restart(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(req): Json<bridle_api::types::RestartRequest>,
) -> Result<Json<bridle_api::types::RestartResponse>, ApiError> {
    if principal.kind != PrincipalKind::Human && principal.id != crate::wake::ORCHESTRATOR {
        return Err(ApiError::forbidden(
            "only the human or external:orchestrator may restart the daemon",
        ));
    }
    if state
        .restart_requested
        .load(std::sync::atomic::Ordering::SeqCst)
        || state.manager.draining()
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "a restart is already under way",
        ));
    }
    if let Some(until) = state.manager.postponed_until() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            format!(
                "restarts are postponed until {}",
                until.format("%Y-%m-%d %H:%M UTC")
            ),
        ));
    }
    if !req.upgrade {
        return perform_restart(&state, &principal.id, None).await.map(Json);
    }

    if state.self_upgrade == crate::config::SelfUpgrade::Main
        && !crate::upgrade::is_bridle_repo(&state.workspace.repo)
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "upgrade_failed",
            crate::upgrade::NOT_BRIDLE_REPO,
        ));
    }
    if !state.upgrader.claim() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "an upgrade is already under way",
        ));
    }
    // A binary another daemon installed after this one started: restart into it, no build.
    if installed_upgrade_due(&state) {
        return Ok(Json(
            start_installed_upgrade(&state, principal.id.clone()).await,
        ));
    }
    if state.self_upgrade == crate::config::SelfUpgrade::Release {
        return restart_upgrade_release(&state).await.map(Json);
    }
    let found = state
        .upgrader
        .newest_green(&state.store, &state.workspace.repo, &state.integration)
        .await;
    let sha = match found {
        Ok(Some(sha)) => sha,
        other => {
            state.upgrader.release();
            let message = match other {
                Ok(_) => format!(
                    "nothing to upgrade to: no commit on {} with green CI is newer than the running binary",
                    state.integration
                ),
                Err(e) => {
                    return Err(ApiError::new(
                        StatusCode::BAD_GATEWAY,
                        "upgrade_failed",
                        format!("could not find a green commit: {e}"),
                    ));
                }
            };
            return Ok(Json(upgrade_reply(&state, false, message).await));
        }
    };
    let short = sha.chars().take(9).collect::<String>();
    let message =
        format!("building {short} (green CI); the daemon restarts itself when it's built");
    let reply = upgrade_reply(&state, false, message.clone()).await;
    let bg = state.clone();
    let who = principal.id.clone();
    tokio::spawn(async move {
        upgrade_in_background(bg, who, sha).await;
    });
    Ok(Json(reply))
}

/// The installed binary is newer than this process and hasn't already failed its self-check
/// or restart.
fn installed_upgrade_due(state: &AppState) -> bool {
    state.upgrader.installed_is_newer(state.started_at)
        && !state.upgrader.failed_before(crate::upgrade::INSTALLED)
}

/// With the upgrade slot claimed: restart into the installed binary (no build), after the same
/// self-check a built one gets, the same drain and the same post-start check and rollback.
async fn start_installed_upgrade(
    state: &AppState,
    who: String,
) -> bridle_api::types::RestartResponse {
    let reply = upgrade_reply(
        state,
        false,
        "the installed binary is newer than the running daemon; restarting into it (no build)"
            .to_string(),
    )
    .await;
    let bg = state.clone();
    tokio::spawn(async move {
        let built = match bg.upgrader.keep_previous_for_installed(&bg.workspace) {
            Ok(()) => bg
                .upgrader
                .check_built(&bg.workspace)
                .await
                .map_err(|e| format!("installed binary refused: {e}")),
            Err(e) => Err(format!("keeping a binary to roll back to: {e}")),
        };
        restart_after_install(
            &bg,
            &who,
            crate::upgrade::INSTALLED,
            "installed",
            built,
            false,
        )
        .await;
    });
    reply
}

/// `restart --upgrade` under `self_upgrade = "release"`, with the upgrade slot claimed: the same
/// lookup as the automatic path (a release newer than the running binary), install started in
/// the background. No poll interval or failed-before check: the human asked.
async fn restart_upgrade_release(
    state: &AppState,
) -> Result<bridle_api::types::RestartResponse, ApiError> {
    let release = match newest_release(state).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            state.upgrader.release();
            let message = format!(
                "nothing to upgrade to: no release of {} is newer than the running binary (v{})",
                crate::release::release_repo(state.release_repo.as_deref()),
                env!("CARGO_PKG_VERSION")
            );
            return Ok(upgrade_reply(state, false, message).await);
        }
        Err(e) => {
            state.upgrader.release();
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "upgrade_failed",
                format!("could not find a release: {e}"),
            ));
        }
    };
    let message = format!(
        "installing release {}; the daemon restarts itself when it's installed",
        release.tag
    );
    let reply = upgrade_reply(state, false, message).await;
    let bg = state.clone();
    tokio::spawn(async move {
        release_upgrade_in_background(bg, release).await;
    });
    Ok(reply)
}

/// The newest release of `release_repo` if it is newer than the running binary.
async fn newest_release(state: &AppState) -> Result<Option<crate::release::Release>, String> {
    let repo = crate::release::release_repo(state.release_repo.as_deref());
    let src = state.upgrader.releases();
    let latest = tokio::task::spawn_blocking(move || src.latest(&repo))
        .await
        .map_err(|e| e.to_string())??;
    Ok(crate::release::is_newer(&latest.tag, env!("CARGO_PKG_VERSION")).then_some(latest))
}

/// The automatic upgrade (`[daemon] self_upgrade`), run on the CI watcher's tick: with a newer
/// green commit, start the same background upgrade as `restart --upgrade` at once, however busy
/// the agents are (the build needs no quiet point; the drain after it makes one). A commit whose
/// upgrade failed isn't retried until main moves on, so a broken build doesn't loop.
pub async fn self_upgrade_tick(state: &AppState) {
    self_upgrade_tick_at(state, Utc::now()).await;
}

/// [`self_upgrade_tick`] at an injected time. A candidate inside `[daemon]
/// self_upgrade_min_interval` of the last upgrade is noted once and left for a later tick.
pub async fn self_upgrade_tick_at(state: &AppState, now: DateTime<Utc>) {
    if state.self_upgrade == crate::config::SelfUpgrade::Off
        || state
            .restart_requested
            .load(std::sync::atomic::Ordering::SeqCst)
        || state.manager.draining()
        || state.manager.postponed_until().is_some()
    {
        return;
    }
    if state.self_upgrade == crate::config::SelfUpgrade::Main
        && !crate::upgrade::is_bridle_repo(&state.workspace.repo)
    {
        tracing::debug!("self-upgrade: {}", crate::upgrade::NOT_BRIDLE_REPO);
        return;
    }
    if !state.upgrader.claim() {
        return;
    }
    if installed_upgrade_due(state) {
        let last = crate::upgrade::last_built_at(&state.store).await;
        if crate::upgrade::interval_passed(last, now, state.self_upgrade_min_interval) {
            tracing::info!("self-upgrade: the installed binary is newer than this daemon");
            start_installed_upgrade(state, "system".to_string()).await;
        } else {
            state.upgrader.release();
        }
        return;
    }
    if state.self_upgrade == crate::config::SelfUpgrade::Release {
        release_upgrade_tick(state).await;
        return;
    }
    let sha = match state
        .upgrader
        .newest_green(&state.store, &state.workspace.repo, &state.integration)
        .await
    {
        Ok(Some(sha)) if !state.upgrader.failed_before(&sha) => sha,
        other => {
            state.upgrader.release();
            if let Err(e) = other {
                tracing::debug!(error = %e, "self-upgrade: no green commit found");
            }
            return;
        }
    };
    let last = crate::upgrade::last_built_at(&state.store).await;
    if !crate::upgrade::interval_passed(last, now, state.self_upgrade_min_interval) {
        state.upgrader.release();
        if state.upgrader.note_deferred(&sha) {
            tracing::info!(
                commit = %sha,
                "self-upgrade: newer green commit held until [daemon] self_upgrade_min_interval has passed"
            );
        }
        return;
    }
    let bg = state.clone();
    tokio::spawn(async move {
        upgrade_in_background(bg, "system".to_string(), sha).await;
    });
}

/// `self_upgrade = "release"`, with the upgrade slot claimed: look for a newer release (at most
/// every half hour) and start installing it. Not finding one, or GitHub being unreachable or
/// rate-limited, is quiet; only a download that went wrong wakes the orchestrator.
async fn release_upgrade_tick(state: &AppState) {
    if !state.upgrader.poll_due() {
        state.upgrader.release();
        return;
    }
    let release = match newest_release(state).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            state.upgrader.release();
            return;
        }
        Err(e) => {
            // At most one line per poll interval; the only trace of a daemon that can't see releases.
            tracing::warn!(error = %e, "self-upgrade: could not look up the newest release");
            state.upgrader.release();
            return;
        }
    };
    if state.upgrader.failed_before(&release.tag) {
        tracing::debug!(tag = %release.tag, "self-upgrade: skipping a release that failed before");
        state.upgrader.release();
        return;
    }
    tracing::info!(tag = %release.tag, "self-upgrade: newer release found");
    let bg = state.clone();
    tokio::spawn(async move {
        release_upgrade_in_background(bg, release).await;
    });
}

/// Download and install a release, then restart as an upgrade does.
async fn release_upgrade_in_background(state: AppState, release: crate::release::Release) {
    let tag = release.tag.clone();
    upgrade_wake(
        &state,
        "upgrade",
        format!("upgrade: installing release {tag}"),
        serde_json::json!({"commit": tag, "stage": "downloading"}),
    )
    .await;
    let installed = match (crate::release::this_target(), crate::exe_path()) {
        (None, _) => Err("no release binary for this platform".to_string()),
        (_, Err(e)) => Err(format!("finding the running binary: {e}")),
        (Some(target), Ok(exe)) => {
            let src = state.upgrader.releases();
            let ws = state.workspace.clone();
            let r = release.clone();
            let ui_dir = bridle_api::discovery::bridle_home().join("ui");
            tokio::task::spawn_blocking(move || {
                crate::release::fetch_and_install(src.as_ref(), &ws, &r, target, &exe, &ui_dir)
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
        }
    };
    if installed.is_ok() {
        fetch_release_workflow(&state, &release).await;
    }
    let built = match installed {
        Ok(()) => state
            .upgrader
            .check_built(&state.workspace)
            .await
            .map_err(|e| format!("installed {tag} but refused to restart into it: {e}")),
        Err(e) => Err(format!(
            "release {tag} not installed; the daemon is unchanged: {e}"
        )),
    };
    // A failure goes to the orchestrator as a wake, not to the human's inbox.
    restart_after_install(&state, "system", &tag, &tag, built, false).await;
}

/// Fetches the new release's workflow checkout beside the binary swap. A failure doesn't stop the
/// upgrade: the next start retries, and until then the previous tag's workflow stays in use.
async fn fetch_release_workflow(state: &AppState, release: &crate::release::Release) {
    let home = bridle_api::discovery::bridle_home();
    // An explicit `workflow` path is the machine's own; leave its tags alone.
    let pinned = crate::config::Config::load_with_home(&state.workspace.repo, Some(&home))
        .map(|c| !crate::workflow_checkout::is_unpinned(&home, c.workflow.as_deref()))
        .unwrap_or(false);
    let repo = crate::release::release_repo(state.release_repo.as_deref());
    if pinned {
        return;
    }
    let src = state.upgrader.releases();
    let tag = release.tag.clone();
    let result = tokio::task::spawn_blocking(move || src.fetch_workflow(&home, &repo, &tag))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    if let Err(e) = result {
        upgrade_wake(
            state,
            "upgrade_failed",
            format!(
                "workflow ({}): no checkout for {}, agents keep the previous tag's: {e}",
                state.project, release.tag
            ),
            serde_json::json!({"commit": release.tag, "stage": "workflow_checkout"}),
        )
        .await;
    }
}

async fn upgrade_reply(
    state: &AppState,
    restarting: bool,
    message: String,
) -> bridle_api::types::RestartResponse {
    bridle_api::types::RestartResponse {
        commit: crate::restart::head(&state.workspace.repo, &state.integration).await,
        agents: Vec::new(),
        stop_limit_secs: (state.stop_grace + std::time::Duration::from_secs(5)).as_secs(),
        restarting,
        message: Some(message),
    }
}

async fn upgrade_wake(state: &AppState, reason: &str, text: String, detail: serde_json::Value) {
    state
        .wakes
        .push(bridle_api::types::WakeReason {
            reason: reason.to_string(),
            text,
            detail,
        })
        .await;
}

async fn upgrade_event(state: &AppState, kind: &str, actor: &str, data: serde_json::Value) {
    let _ = state
        .emitter
        .emit(kind, actor.to_string(), None, data)
        .await;
}

/// Build, then drain and restart. Every step is an `upgrade.*` event; only what needs attention
/// wakes the orchestrator: the `restart` wake from `perform_restart`, `upgrade_draining` if the
/// drain takes over an hour, and a real build or self-check failure (also told to the human).
async fn upgrade_in_background(state: AppState, who: String, sha: String) {
    use bridle_api::types::event_kind as ek;
    let short: String = sha.chars().take(9).collect();
    if !crate::upgrade::needs_build(&state.store, &state.workspace.repo, &sha).await {
        // Nothing the binary is built from changed: count the commit as built, don't restart.
        crate::upgrade::record_built(&state.store, &sha).await;
        state.upgrader.release();
        upgrade_event(
            &state,
            ek::UPGRADE_SKIPPED,
            &who,
            serde_json::json!({
                "commit": sha,
                "reason": "no change to anything the binary is built from",
            }),
        )
        .await;
        return;
    }
    upgrade_event(
        &state,
        ek::UPGRADE_BUILDING,
        &who,
        serde_json::json!({"commit": sha}),
    )
    .await;
    let built = match state.upgrader.build(&state.workspace, &sha).await {
        Ok(()) => state
            .upgrader
            .check_built(&state.workspace)
            .await
            .map_err(|e| format!("built {short} but refused to restart into it: {e}")),
        Err(e) => Err(format!(
            "build of {short} failed; the daemon is unchanged: {e}"
        )),
    };
    restart_after_install(&state, &who, &sha, &short, built, true).await;
}

/// The shared end of an upgrade: with the new binary in place (`built`), restart at a quiet
/// point; any failure leaves the running daemon as it was, wakes the orchestrator and tells the
/// human if `tell_human`. `sha` is what's recorded as built (a commit, or a release tag).
const CANCELLED: &str = "cancelled";

async fn restart_after_install(
    state: &AppState,
    who: &str,
    sha: &str,
    short: &str,
    built: Result<(), String>,
    tell_human: bool,
) {
    use bridle_api::types::event_kind as ek;
    let outcome = match built {
        Ok(()) => {
            upgrade_event(
                state,
                ek::UPGRADE_BUILT,
                who,
                serde_json::json!({"commit": sha}),
            )
            .await;
            upgrade_event(
                state,
                ek::UPGRADE_DRAINING,
                who,
                serde_json::json!({"commit": sha}),
            )
            .await;
            // The drain stays on once the restart is certain (the daemon is about to exec);
            // `perform_restart` lifts it on any error so the daemon is never frozen for good.
            perform_restart(state, who, Some(sha))
                .await
                .map(|_| ())
                .map_err(|e| {
                    if e.code == "cancelled" {
                        CANCELLED.to_string()
                    } else {
                        format!("built {short} but did not restart: {}", e.message)
                    }
                })
        }
        Err(e) => Err(e),
    };
    state.upgrader.release();
    let Err(text) = outcome else { return };
    if text.ends_with(CANCELLED) {
        // Cancelled on purpose: not a failure, and the built binary stays for the next cycle.
        upgrade_event(
            state,
            "upgrade.cancelled",
            who,
            serde_json::json!({"commit": sha}),
        )
        .await;
        return;
    }
    state.upgrader.note_failed(sha);
    tracing::warn!(%text, "upgrade failed");
    upgrade_event(
        state,
        ek::UPGRADE_FAILED,
        who,
        serde_json::json!({"commit": sha, "error": text}),
    )
    .await;
    // Every project's daemon reports to the same readers: say which one failed.
    let said = format!("upgrade ({}): {text}", state.project);
    upgrade_wake(
        state,
        "upgrade_failed",
        said.clone(),
        serde_json::json!({"commit": sha, "stage": "failed", "error": text}),
    )
    .await;
    if !tell_human {
        return;
    }
    let _ = state
        .manager
        .send(
            "system".to_string(),
            ToTarget::Human,
            MessageKind::Note,
            said,
            When::Idle,
            None,
        )
        .await;
}

/// Drain the daemon (no spawns, claims or new turns; see `AgentManager::set_draining`), wait
/// with no timeout until no agent is mid-turn and no spawn is in flight (never cutting a turn
/// off), record who was running, then trigger the shutdown sequence with `restart_requested` set
/// so `run` execs. `built` is the commit an upgrade built, remembered once the restart is
/// certain. Past [`AppState::drain_wake_after`] of waiting it wakes the orchestrator once.
async fn perform_restart(
    state: &AppState,
    who: &str,
    built: Option<&str>,
) -> Result<bridle_api::types::RestartResponse, ApiError> {
    state.manager.set_draining(true);
    state
        .manager
        .set_upgrade_waiting(built.map(|s| s.chars().take(9).collect()));
    let result = drain_and_restart(state, who, built).await;
    if result.is_err() {
        state.lands.reopen();
        state.manager.set_upgrade_waiting(None);
        state.manager.lift_drain().await;
    }
    result
}

/// "a spawning agent: incident-2y3m, 77 min" for each spawn in flight.
fn spawn_holder_labels(holders: &[crate::supervisor::SpawnHolder]) -> Vec<String> {
    holders
        .iter()
        .map(|h| {
            format!(
                "a spawning agent: {}, {} min",
                h.name,
                h.started.elapsed().as_secs() / 60
            )
        })
        .collect()
}

/// Whether a process with this pid exists (signal 0). EPERM still means it exists.
fn pid_alive(pid: i32) -> bool {
    !matches!(
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
        Err(nix::errno::Errno::ESRCH)
    )
}

/// What holds a drain's quiet point, by name, for the status line and the `upgrade_draining`
/// wake: each agent mid-turn (and how long the turn has run), each spawn in flight, each land
/// and a postponement. A busy agent whose process is gone is marked "stale?": the drain would
/// wait on it forever. Nothing is released here; a person decides (br-ef3u).
fn drain_holder_labels(
    busy: &[bridle_api::types::Agent],
    spawns: &[crate::supervisor::SpawnHolder],
    lands: &[(String, u64)],
    postponed: Option<chrono::DateTime<chrono::Utc>>,
    alive: impl Fn(i32) -> bool,
) -> Vec<String> {
    let now = chrono::Utc::now();
    let mut out: Vec<String> = busy
        .iter()
        .map(|a| {
            let mut s = format!("{} ({}", a.name, a.state.as_str());
            if let Some(t) = a.turn_started_at {
                s.push_str(&format!(", turn {} min", (now - t).num_minutes().max(0)));
            }
            s.push(')');
            match a.pid {
                Some(pid) if alive(pid) => {}
                Some(pid) => s.push_str(&format!(" stale? pid {pid} is not running")),
                None => s.push_str(" stale? no process recorded"),
            }
            s
        })
        .collect();
    out.extend(spawn_holder_labels(spawns));
    out.extend(
        lands
            .iter()
            .map(|(t, secs)| format!("landing {t}, {} min", secs / 60)),
    );
    if let Some(t) = postponed {
        out.push(format!("postponed until {}", t.to_rfc3339()));
    }
    out
}

async fn drain_and_restart(
    state: &AppState,
    who: &str,
    built: Option<&str>,
) -> Result<bridle_api::types::RestartResponse, ApiError> {
    let started = tokio::time::Instant::now();
    let mut woke = false;
    let running = loop {
        if state.manager.take_cancel_drain() {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "cancelled",
                "the pending restart was cancelled",
            ));
        }
        // A spawn past the timeout is stuck (its own timeout should have ended it); it doesn't
        // hold the restart. Busy agents are still waited for.
        let limit = state.manager.spawn_timeout();
        let holders = state.manager.spawn_holders();
        let spawning = holders.iter().any(|h| h.started.elapsed() <= limit);
        let running: Vec<_> = state
            .store
            .list_agents(false)
            .await?
            .into_iter()
            .filter(|a| a.state.is_running())
            .collect();
        let busy: Vec<_> = running
            .iter()
            .filter(|a| a.state != bridle_api::types::AgentState::Idle)
            .cloned()
            .collect();
        let landing = state.lands.holding(state.lands.cap());
        // Last, so the lands close only when everything else is quiet.
        let overdue = if busy.is_empty()
            && !spawning
            && landing.is_empty()
            && state.manager.postponed_until().is_none()
        {
            state.lands.close_if_quiet(state.lands.cap())
        } else {
            None
        };
        if let Some(overdue) = overdue {
            for l in &overdue {
                let text = format!(
                    "the restart went ahead over the land of {}, which had run {} min (past the \
                     {} min cap); its check was stopped. Land it again.",
                    l.task,
                    l.secs / 60,
                    state.lands.cap().as_secs() / 60
                );
                tracing::error!(task = %l.task, secs = l.secs, "restart: forced over a land");
                let _ = state
                    .emitter
                    .emit(
                        "restart.land_forced",
                        crate::supervisor::system_principal().id,
                        None,
                        serde_json::json!({"task": l.task, "secs": l.secs}),
                    )
                    .await;
                use crate::orchestrator::Incidents;
                crate::orchestrator::RealIncidents {
                    manager: state.manager.clone(),
                    emitter: state.emitter.clone(),
                }
                .record(&text)
                .await;
                l.stop_check();
            }
            for h in &holders {
                tracing::error!(agent = %h.name, secs = h.started.elapsed().as_secs(), "restart: not waiting on a stuck spawn");
                let _ = state
                    .emitter
                    .emit(
                        "restart.stuck_spawn",
                        crate::supervisor::system_principal().id,
                        None,
                        serde_json::json!({"agent": h.name, "secs": h.started.elapsed().as_secs()}),
                    )
                    .await;
            }
            break running;
        }
        if !woke && started.elapsed() >= state.drain_wake_after {
            woke = true;
            let still = drain_holder_labels(
                &busy,
                &holders,
                &state.lands.holding_for(state.lands.cap()),
                state.manager.postponed_until(),
                pid_alive,
            )
            .join("; ");
            upgrade_wake(
                state,
                "upgrade_draining",
                format!(
                    "the restart has been draining for {} min; still held by: {still}",
                    started.elapsed().as_secs() / 60
                ),
                serde_json::json!({
                    "agents": busy.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
                    "spawning": spawning,
                }),
            )
            .await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    };
    let ids: Vec<String> = running.iter().map(|a| a.id.clone()).collect();
    let from_commit =
        crate::restart::running_commit(&state.store, &state.workspace.repo, &state.integration)
            .await;
    crate::restart::record(&state.store, &ids).await?;
    if let Some(sha) = built {
        crate::rollback::arm(&state.workspace).map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                format!("not restarted: {e:#}"),
            )
        })?;
        // An already-installed binary has no commit to remember.
        if sha != crate::upgrade::INSTALLED {
            crate::upgrade::record_built(&state.store, sha).await;
        }
    }
    // After the new binary is in place: record what it is signed as (evidence for a firewall
    // outage), and restart the other launchd jobs onto it (ticket 7bs2).
    let upgraded = built.is_some();
    // Bounded: codesign can stall under load, and a restart must not wait on evidence.
    let signature = tokio::task::spawn_blocking(move || {
        if let Ok(exe) = crate::exe_path() {
            crate::signing::log_signature(&exe);
            if upgraded {
                let jobs = crate::signing::restart_launchd_jobs(&exe);
                if !jobs.is_empty() {
                    tracing::info!(?jobs, "restarted launchd jobs onto the upgraded binary");
                }
            }
        }
    });
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), signature).await;
    let commit =
        crate::restart::running_commit(&state.store, &state.workspace.repo, &state.integration)
            .await;
    let names: Vec<String> = running.into_iter().map(|a| a.name).collect();
    state
        .wakes
        .push(bridle_api::types::WakeReason {
            reason: "restart".to_string(),
            text: format!(
                "daemon restarting at {} ({} agents to resume)",
                commit.as_deref().unwrap_or("?"),
                names.len()
            ),
            detail: serde_json::json!({"commit": commit, "agents": names}),
        })
        .await;
    tracing::warn!(principal = %who, "restart requested via POST /v1/restart");
    let expected_back = crate::restart::last_restart_secs(&state.store).await;
    crate::restart::note_stopping(&state.store).await;
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match built {
        Some(sha) => {
            let (text, detail) = upgrade_stop(&at, who, sha, from_commit.as_deref(), expected_back);
            state.waiters.set_stop_reason(text);
            state.waiters.set_stop_detail(detail);
        }
        None => state
            .waiters
            .set_stop_reason(format!("restarting by request (requested by {who})")),
    }
    state
        .restart_requested
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let _ = state.shutdown_tx.send(true);
    Ok(bridle_api::types::RestartResponse {
        commit,
        agents: names,
        stop_limit_secs: (state.stop_grace + std::time::Duration::from_secs(5)).as_secs(),
        restarting: true,
        message: None,
    })
}

/// What a waiter ended by an upgrade is told: the exit-6 text and the same facts as fields.
fn upgrade_stop(
    at: &str,
    who: &str,
    sha: &str,
    from: Option<&str>,
    expected_back_secs: Option<u64>,
) -> (String, serde_json::Value) {
    let to: String = sha.chars().take(9).collect();
    let mut text =
        format!("restarting for an internal upgrade to {to} (requested by {who}) at {at}");
    if let Some(from) = from {
        text.push_str(&format!(", from {from}"));
    }
    if let Some(n) = expected_back_secs {
        text.push_str(&format!(", back in ~{n} s"));
    }
    let detail = serde_json::json!({
        "reason": "upgrade",
        "at": at,
        "from": from,
        "to": to,
        "expected_back_secs": expected_back_secs,
    });
    (text, detail)
}

#[derive(serde::Deserialize)]
struct RebuildQuery {
    #[serde(default)]
    from_origin: bool,
}

/// `bridle daemon rebuild` (docs/design/overview.md, "`bridle daemon rebuild` recreates
/// the database from the project's state branch"): reconstructs
/// `tasks`/`edges`/`open_questions` from the state branch alone. Human-only,
/// like `shutdown`; refuses (409) rather than overwrites if the database
/// already has rows in any of those tables.
async fn rebuild(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<RebuildQuery>,
) -> Result<Json<RebuildResponse>, ApiError> {
    require_human(&principal)?;
    let origin = if q.from_origin {
        Some(state.tasks.fetch_state_from_origin().await.describe())
    } else {
        None
    };
    state.tasks.rebuild_from_state_branch().await?;
    Ok(Json(RebuildResponse { origin }))
}

#[cfg(test)]
mod tests {
    //! `resolve_claimed_by` alone, not `list_tasks`'s use of it: reaching a
    //! `claimed` task needs `planned` first, and there's no `plan` endpoint
    //! yet (same gap `tasks_test.rs` notes for claim/release), so the
    //! end-to-end `?claimed_by=` filter is exercised at the `TicketManager`
    //! level instead (`tasks.rs`, `claim_blocks_ready_and_release_unblocks_it`).
    use super::*;

    fn task_with_body(body: &str) -> Ticket {
        serde_json::from_value(serde_json::json!({
            "id": "t1", "title": "t", "kind": "feature", "state": "open",
            "body": body, "thread": [],
            "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
        }))
        .expect("task")
    }

    #[test]
    fn submitter_found_pending_and_after_accept() {
        let pending = task_with_body("submitted by external:a@remus\n\nthe ask");
        assert_eq!(submitter_of(&pending), Some("external:a@remus"));
        let accepted = task_with_body(
            "docs/tickets/open/x-abcd.md\n\nsubmitted by external:a@remus\n\nthe ask",
        );
        assert_eq!(submitter_of(&accepted), Some("external:a@remus"));
        assert_eq!(submitter_of(&task_with_body("no marker")), None);
    }

    #[test]
    fn upgrade_stop_says_when_from_to_and_downtime() {
        let (text, d) = upgrade_stop(
            "2026-10-17T01:00:00Z",
            "system",
            "0454f3b8bcafe",
            Some("aaa1111"),
            Some(12),
        );
        assert_eq!(
            text,
            "restarting for an internal upgrade to 0454f3b8b (requested by system) at 2026-10-17T01:00:00Z, from aaa1111, back in ~12 s"
        );
        assert_eq!(d["reason"], "upgrade");
        assert_eq!(d["at"], "2026-10-17T01:00:00Z");
        assert_eq!(d["from"], "aaa1111");
        assert_eq!(d["to"], "0454f3b8b");
        assert_eq!(d["expected_back_secs"], 12);
        let (text, d) = upgrade_stop("t", "system", "abc", None, None);
        assert!(
            !text.contains("back in") && !text.contains("from"),
            "{text}"
        );
        assert!(d["expected_back_secs"].is_null());
    }

    #[test]
    fn only_held_role_tokens_count_as_rejected_roles() {
        let held = vec![
            ("human".to_string(), "h-tok".to_string()),
            ("aide".to_string(), "a-tok".to_string()),
        ];
        assert_eq!(held_role(held.clone(), "a-tok").as_deref(), Some("aide"));
        assert_eq!(held_role(held.clone(), "random"), None, "random token");
        assert_eq!(held_role(held, "h-tok"), None, "the human token");
    }

    #[test]
    fn reserved_base_matches_exact_or_dash_prefix_case_insensitively() {
        let roles = vec!["custom".to_string()];
        for n in [
            "pm",
            "pm-1",
            "Advisor-Jim",
            "orchestrator",
            "manager-2",
            "custom-a",
        ] {
            assert!(reserved_base(&roles, n).is_some(), "{n}");
        }
        for n in [
            "pmx",
            "managers",
            "send-hint",
            "worker1",
            "my-pm",
            "custom2",
        ] {
            assert!(reserved_base(&roles, n).is_none(), "{n}");
        }
    }

    #[test]
    fn token_less_local_only_for_loopback_reads() {
        use axum::http::Method;
        let lo = Some("127.0.0.1:5000".parse().expect("addr"));
        let lo6 = Some("[::1]:5000".parse().expect("addr"));
        let remote = Some("100.64.0.7:5000".parse().expect("addr"));
        assert!(grants_local(&Method::GET, lo));
        assert!(grants_local(&Method::HEAD, lo6));
        assert!(!grants_local(&Method::GET, remote));
        assert!(!grants_local(&Method::GET, None));
        assert!(!grants_local(&Method::POST, lo));
    }

    async fn store() -> (Store, tempfile::TempDir) {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = Store::open(tmp.path().join("bridle.db"))
            .await
            .expect("open store");
        (store, tmp)
    }

    #[tokio::test]
    async fn daemon_shutdown_stops_are_told_apart_from_other_stops() {
        use crate::store::NewAgent;
        let (store, _tmp) = store().await;
        let mut flags = Vec::new();
        for (name, reason) in [("a", "daemon_shutdown"), ("b", "sigterm")] {
            let agent = store
                .insert_agent(NewAgent {
                    name: name.to_string(),
                    role: "worker".to_string(),
                    model: "sonnet".to_string(),
                    session_id: format!("sess-{name}"),
                    workdir_kind: "worktree".to_string(),
                    cwd: "/ws".to_string(),
                    worktree: None,
                    branch: Some(format!("bridle/{name}")),
                    created_by: "human".to_string(),
                    extra_allowed_tools: Vec::new(),
                    extra_env: Vec::new(),
                    components: Vec::new(),
                })
                .await
                .expect("insert");
            store
                .set_agent_exit(
                    &agent.id,
                    bridle_api::types::ExitInfo {
                        code: None,
                        signal: None,
                        reason: reason.to_string(),
                    },
                )
                .await
                .expect("exit");
            let agent = store
                .get_agent(&agent.id)
                .await
                .expect("get")
                .expect("some");
            flags.push(stopped_by_daemon_shutdown(&agent));
        }
        assert_eq!(flags, [true, false]);
    }

    fn fake_agent(name: &str, pid: Option<i32>, turn_min: i64) -> bridle_api::types::Agent {
        let now = chrono::Utc::now();
        bridle_api::types::Agent {
            id: format!("a-{name}"),
            name: name.to_string(),
            role: "worker".to_string(),
            state: bridle_api::types::AgentState::Working,
            model: "m".to_string(),
            session_id: "s".to_string(),
            pid,
            cwd: "/".to_string(),
            worktree: None,
            branch: None,
            created_at: now,
            updated_at: now,
            last_event_at: None,
            turns: 0,
            turn_started_at: Some(now - chrono::Duration::minutes(turn_min)),
            cost_usd_total: 0.0,
            context_tokens: None,
            exit: None,
            created_by: crate::supervisor::system_principal().id,
            held_messages: 0,
            unacked_messages: 0,
            components: Vec::new(),
        }
    }

    #[test]
    fn drain_holders_are_named_and_a_dead_process_is_marked_stale() {
        let busy = [
            fake_agent("live", Some(10), 12),
            fake_agent("dead", Some(11), 90),
            fake_agent("none", None, 1),
        ];
        let spawns = [crate::supervisor::SpawnHolder {
            name: "slow".to_string(),
            started: std::time::Instant::now(),
        }];
        let lands = [("br-aaaa".to_string(), 125)];
        let until = chrono::Utc::now() + chrono::Duration::minutes(5);
        let got = drain_holder_labels(&busy, &spawns, &lands, Some(until), |pid| pid == 10);
        assert_eq!(got[0], "live (working, turn 12 min)");
        assert_eq!(
            got[1],
            "dead (working, turn 90 min) stale? pid 11 is not running"
        );
        assert_eq!(
            got[2],
            "none (working, turn 1 min) stale? no process recorded"
        );
        assert_eq!(got[3], "a spawning agent: slow, 0 min");
        assert_eq!(got[4], "landing br-aaaa, 2 min");
        assert!(got[5].starts_with("postponed until "), "{got:?}");
        assert!(drain_holder_labels(&[], &[], &[], None, |_| true).is_empty());
    }

    #[tokio::test]
    async fn resolve_claimed_by_resolves_me_to_the_caller_and_passes_the_rest_through() {
        let (store, _tmp) = store().await;

        async fn resolve(store: &Store, principal: &Principal, raw: &str) -> String {
            resolve_claimed_by(store, principal, raw)
                .await
                .unwrap_or_else(|_| panic!("resolve_claimed_by({raw:?}) failed"))
        }

        let human = Principal {
            id: "human".to_string(),
            kind: PrincipalKind::Human,
        };
        assert_eq!(resolve(&store, &human, "me").await, "human");

        let agent = Principal {
            id: "agent:w1".to_string(),
            kind: PrincipalKind::Agent,
        };
        assert_eq!(
            resolve(&store, &agent, "me").await,
            "agent:w1",
            "an agent's own claimed_by is its PrincipalId verbatim, not the stable agent id"
        );

        assert_eq!(
            resolve(&store, &human, "agent:w2").await,
            "agent:w2",
            "an explicit claimant id not naming a known agent passes through unchanged"
        );
    }

    #[test]
    fn a_land_holds_the_drain_until_it_ends_or_passes_the_cap() {
        let lands = Lands::default();
        let cap = std::time::Duration::from_secs(60);
        assert!(lands.holding(cap).is_empty());
        let g = lands.begin("br-aaaa").expect("open");
        assert_eq!(lands.holding(cap), vec!["br-aaaa".to_string()]);
        // Past the cap a stuck land no longer holds the restart.
        assert!(lands.holding(std::time::Duration::ZERO).is_empty());
        drop(g);
        assert!(
            lands.holding(cap).is_empty(),
            "dropping the guard ends the hold"
        );
    }

    #[test]
    fn closing_at_the_quiet_point_refuses_later_lands_and_reports_overdue_ones() {
        let lands = Lands::default();
        let cap = std::time::Duration::from_secs(60);
        let held = lands.begin("br-aaaa").expect("open");
        assert!(
            lands.close_if_quiet(cap).is_none(),
            "a land within the cap holds"
        );
        let second = lands.begin("br-bbbb");
        assert!(second.is_some(), "not closed while a land holds");
        let overdue = lands
            .close_if_quiet(std::time::Duration::ZERO)
            .expect("past the cap");
        assert_eq!(overdue.len(), 2);
        assert!(lands.begin("br-cccc").is_none(), "closed for the restart");
        lands.reopen();
        assert!(lands.begin("br-cccc").is_some());
        drop((held, second));
    }

    #[tokio::test]
    async fn an_overdue_lands_check_group_is_stopped() {
        let lands = Lands::default();
        let g = lands.begin("br-aaaa").expect("open");
        let dir = std::env::temp_dir();
        let pgid = g.pgid();
        let run = tokio::spawn(async move {
            crate::integrator::run_check_for_test(&dir, "sleep 300 & wait", &pgid).await
        });
        for _ in 0..100 {
            if g.pgid().load(std::sync::atomic::Ordering::SeqCst) != 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        let overdue = lands
            .close_if_quiet(std::time::Duration::ZERO)
            .expect("past the cap");
        overdue[0].stop_check();
        let r = tokio::time::timeout(std::time::Duration::from_secs(10), run)
            .await
            .expect("the check ended")
            .expect("joined");
        assert!(r.is_err(), "a killed check is a failed check");
    }

    #[tokio::test]
    async fn an_overdue_lands_check_children_in_their_own_groups_are_stopped_too() {
        // As nextest does: a child that leaves the check's process group.
        let lands = Lands::default();
        let g = lands.begin("br-aaaa").expect("open");
        let dir = tempfile::tempdir().expect("tmp");
        let pidfile = dir.path().join("pid");
        let cmd = format!(
            "perl -e 'setpgrp(0,0); exec \"sleep\",\"300\"' & echo $! > {}; wait",
            pidfile.display()
        );
        let pgid = g.pgid();
        let wd = dir.path().to_path_buf();
        let run =
            tokio::spawn(
                async move { crate::integrator::run_check_for_test(&wd, &cmd, &pgid).await },
            );
        let mut child = 0i32;
        for _ in 0..200 {
            if let Ok(t) = std::fs::read_to_string(&pidfile)
                && let Ok(p) = t.trim().parse()
            {
                child = p;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(child > 1, "the child started");
        let overdue = lands
            .close_if_quiet(std::time::Duration::ZERO)
            .expect("past the cap");
        overdue[0].stop_check();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), run).await;
        let alive = || nix::sys::signal::kill(nix::unistd::Pid::from_raw(child), None).is_ok();
        for _ in 0..100 {
            if !alive() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(!alive(), "the child in its own group survived the stop");
    }
}

#[cfg(test)]
mod unread_note_tests {
    use super::not_listening;

    #[test]
    fn a_per_project_role_names_no_other_project() {
        for name in ["aide", "advisor"] {
            assert_eq!(
                not_listening(name, "bridle", vec!["notes".to_string()]),
                format!("no {name} is listening on bridle; the mail waits in its inbox there")
            );
        }
    }

    #[test]
    fn a_named_advisor_is_pointed_at_where_it_has_written_from() {
        assert_eq!(
            not_listening(
                "advisor/finale",
                "bridle",
                vec!["notes".to_string(), "bridle".to_string()]
            ),
            "no advisor/finale is listening on bridle; it has written from elsewhere: \
             send to advisor/finale@notes"
        );
    }
}
