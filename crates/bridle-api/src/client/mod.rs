//! An async HTTP/SSE client for the bridle daemon API. See
//! docs/design/agent-host/api.md for the endpoint list this mirrors.

mod sse;

use bytes::Bytes;
use futures::{Stream, StreamExt};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::types::{
    AddQueueTierRequest, Agent, AgentStatusList, AgentStatusQuery, AllocPortRequest,
    AnswerQuestionRequest, ApiErrorResponse, AskQuestionRequest, BudgetHoldRequest,
    BudgetOverrideRequest, BudgetStatus, BuiltTicketRequest, Conflict, ConnectBackRequest,
    ConnectBackResponse, DoneTicketRequest, DropTicketRequest, Edge, EditTicketRequest, Event,
    EventQuery, ForwardAck, ForwardRequest, ForwardState, Handover, HandoverDone, Health,
    HelloRequest, HoldOrchestratorRequest, HoldRequest, HoldTicketRequest, HotFixOverrideRequest,
    ImpactCheckRequest, ImpactReport, IncidentNotice, Interaction, InteractionsQuery,
    InterruptRequest, InterruptResponse, LandRequest, LandResult, MaxWorkersRequest, Message,
    MessageQuery, NewEdgeRequest, NewTicketRequest, NoteTicketRequest, OpenQuestion,
    OrchestratorHold, OrchestratorWakeQuery, OutboxEntry, OutboxSendRequest, PeerSubmitRequest,
    PeerTokenCreateRequest, PeerWatchRequest, PortAllocation, PrincipalWakeQuery,
    PrincipalWakeResponse, ProbeRequest, ProbeResult, PushResult, Queue, Queued, RateLimitPoint,
    Recipient, RemoteSubmitRequest, RemoteWatchRequest, RemoveEdgeQuery, RemoveQuery, RenewRequest,
    ResolveConflictRequest, RestartHoldRequest, RestartHoldResponse, RestartRequest,
    RestartResponse, ResumeRequest, ReviewAddRequest, ReviewAddResponse, ReviewNowRequest,
    ReviewNowResponse, Schedule, ScheduleAddRequest, ScheduleListQuery, SendBackTicketRequest,
    SendRequest, SessionEnd, SessionInfo, SessionKeep, SessionRegister, SetImpactRequest,
    SetKindRequest, SetPriorityRequest, SetQueueRequest, SetSummaryRequest, ShutdownResponse,
    SpawnRequest, Status, StatusLineReport, StopRequest, StopWakeRequest, StopWakeResponse,
    SubmitTicketRequest, Ticket, TicketQuery, TokenCreateRequest, TokenCreated, TokenInfo,
    TranscriptLine, TranscriptQuery, Usage, UsageBreakdown, UsageBreakdownQuery, UsageGroups,
    UsageGroupsQuery, UsageHistoryQuery, UsageInstance, UsageInstancesQuery, UsagePeriods,
    UsagePeriodsQuery, UsageSeries, UsageSeriesQuery, UsageSessionTurn, UsageSessions,
    UsageSessionsQuery, WakeResponse, WakeStatusQuery, WakeStatusResponse, WriteHandoverRequest,
};

pub use bridle_docs::documents::{
    Document, DocumentMatches, DocumentSaved, DocumentWrite, LinkResolveRequest, ResolvedLink,
    ResolvedLinks, SearchQuery,
};
pub use bridle_docs::specs::{ProjectSpecs, SpecFile};

/// `v1/documents/<each part of the path>`: a path's slashes are separators, not escaped.
fn document_segments(path: &str) -> Vec<&str> {
    ["v1", "documents"]
        .into_iter()
        .chain(path.split('/'))
        .collect()
}

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("could not reach the daemon: {0}")]
    Unreachable(String),
    #[error("{code}: {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
    },
    #[error("failed to decode response: {0}")]
    Decode(String),
    #[error("{0}")]
    Other(String),
}

/// A thin, cloneable HTTP client for one daemon.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    token: Option<String>,
    /// A named advisor's label (`BRIDLE_ADVISOR_NAME`), sent as [`ADVISOR_HEADER`].
    advisor: Option<String>,
}

/// Header a named advisor's CLI adds so the daemon signs its messages `external:advisor/<name>`.
pub const ADVISOR_HEADER: &str = "x-bridle-advisor";

/// The project the caller listens on (docs/design/agent-addressing.md, "What a message
/// carries"). A label, not proof.
pub const PROJECT_HEADER: &str = "x-bridle-project";

/// The env var fixing a launched session's or spawned agent's home project. Not
/// `BRIDLE_PROJECT`, which one command may set to reach another daemon.
pub const ENV_SENDER_PROJECT: &str = "BRIDLE_SENDER_PROJECT";

static SENDER_PROJECT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sets what every client made by this process states as its project. Called once by the CLI;
/// a process-wide value so no construction site can forget it.
pub fn set_sender_project(project: String) {
    let _ = SENDER_PROJECT.set(project);
}

impl Client {
    pub fn new(base_url: impl Into<String>, token: Option<String>) -> Self {
        let mut base_url = base_url.into();
        while base_url.ends_with('/') {
            base_url.pop();
        }
        Self {
            http: reqwest::Client::new(),
            base_url,
            token,
            advisor: None,
        }
    }

    /// Like [`Client::new`], but every request gives up after `timeout`
    /// instead of waiting on reqwest's (much longer) default. For callers
    /// that must never hang, e.g. `bridle statusline` on the human's
    /// interactive prompt.
    pub fn new_with_timeout(
        base_url: impl Into<String>,
        token: Option<String>,
        timeout: std::time::Duration,
    ) -> Self {
        let mut base_url = base_url.into();
        while base_url.ends_with('/') {
            base_url.pop();
        }
        Self {
            http: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .expect("building a plain http client with a timeout never fails"),
            base_url,
            token,
            advisor: None,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Sends as the named advisor `name` (a label on the shared advisor token, not proof).
    pub fn with_advisor(mut self, name: Option<String>) -> Self {
        self.advisor = name.filter(|n| !n.is_empty());
        self
    }

    fn build_url(&self, segments: &[&str]) -> Result<reqwest::Url, ClientError> {
        let mut url = reqwest::Url::parse(&self.base_url)
            .map_err(|e| ClientError::Other(format!("invalid base url {}: {e}", self.base_url)))?;
        {
            let mut segs = url.path_segments_mut().map_err(|()| {
                ClientError::Other(format!("base url {} cannot be a base", self.base_url))
            })?;
            segs.extend(segments);
        }
        Ok(url)
    }

    fn request(&self, method: Method, segments: &[&str]) -> Result<RequestBuilder, ClientError> {
        let url = self.build_url(segments)?;
        let mut req = self.http.request(method, url);
        if let Some(t) = &self.token {
            req = req.bearer_auth(t);
        }
        if let Some(a) = &self.advisor {
            req = req.header(ADVISOR_HEADER, a);
        }
        if let Some(p) = SENDER_PROJECT.get() {
            req = req.header(PROJECT_HEADER, p);
        }
        Ok(req)
    }

    async fn get_json<T: DeserializeOwned>(&self, segments: &[&str]) -> Result<T, ClientError> {
        let req = self.request(Method::GET, segments)?;
        self.send_json(req).await
    }

    async fn get_json_query<T: DeserializeOwned, Q: Serialize + ?Sized>(
        &self,
        segments: &[&str],
        query: &Q,
    ) -> Result<T, ClientError> {
        let req = self.request(Method::GET, segments)?.query(query);
        self.send_json(req).await
    }

    async fn post_json<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        segments: &[&str],
        body: &B,
    ) -> Result<T, ClientError> {
        let req = self.request(Method::POST, segments)?.json(body);
        self.send_json(req).await
    }

    async fn post_empty<T: DeserializeOwned>(&self, segments: &[&str]) -> Result<T, ClientError> {
        let req = self.request(Method::POST, segments)?;
        self.send_json(req).await
    }

    async fn patch_json<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        segments: &[&str],
        body: &B,
    ) -> Result<T, ClientError> {
        let req = self.request(Method::PATCH, segments)?.json(body);
        self.send_json(req).await
    }

    async fn send_json<T: DeserializeOwned>(&self, req: RequestBuilder) -> Result<T, ClientError> {
        let resp = send_with_old_path_fallback(req).await?;
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ClientError::Decode(e.to_string()))?;
        if status.is_success() {
            serde_json::from_slice(&bytes).map_err(|e| ClientError::Decode(e.to_string()))
        } else {
            Err(self.api_error(status, &bytes).await)
        }
    }

    async fn send_unit(&self, req: RequestBuilder) -> Result<(), ClientError> {
        let resp = send_with_old_path_fallback(req).await?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| ClientError::Decode(e.to_string()))?;
            Err(self.api_error(status, &bytes).await)
        }
    }

    async fn health_version(&self) -> Option<String> {
        let req = self.request(Method::GET, &["v1", "health"]).ok()?;
        let resp = req.send().await.ok()?;
        resp.json::<Health>().await.ok().map(|h| h.version)
    }

    /// An unmatched route (404, empty body, after the old-path fallback) means an older daemon
    /// without the command: say so, with its version when `/v1/health` answers.
    async fn api_error(&self, status: StatusCode, body: &[u8]) -> ClientError {
        if status != StatusCode::NOT_FOUND || !body.is_empty() {
            return parse_api_error(status, body);
        }
        // Not `self.health()`: that goes through this path, and an async fn can't recurse.
        let version = match self.health_version().await {
            Some(v) => format!(" (version {v})"),
            None => String::new(),
        };
        ClientError::Api {
            status: status.as_u16(),
            code: "unsupported".to_string(),
            message: format!(
                "the daemon at {}{version} doesn't have this command; upgrade it",
                self.base_url
            ),
        }
    }

    // ---------- health / status ----------

    pub async fn health(&self) -> Result<Health, ClientError> {
        self.get_json(&["v1", "health"]).await
    }

    pub async fn status(&self) -> Result<Status, ClientError> {
        self.get_json(&["v1", "status"]).await
    }

    // ---------- agents ----------

    pub async fn agent_status(
        &self,
        query: &AgentStatusQuery,
    ) -> Result<AgentStatusList, ClientError> {
        self.get_json_query(&["v1", "agent-status"], query).await
    }

    pub async fn list_agents(&self) -> Result<Vec<Agent>, ClientError> {
        self.get_json(&["v1", "agents"]).await
    }

    pub async fn spawn(&self, req: &SpawnRequest) -> Result<Agent, ClientError> {
        self.post_json(&["v1", "agents"], req).await
    }

    pub async fn get_agent(&self, id: &str) -> Result<Agent, ClientError> {
        self.get_json(&["v1", "agents", id]).await
    }

    pub async fn send_to_agent(&self, id: &str, req: &SendRequest) -> Result<Message, ClientError> {
        self.post_json(&["v1", "agents", id, "messages"], req).await
    }

    pub async fn interrupt(
        &self,
        id: &str,
        req: &InterruptRequest,
    ) -> Result<InterruptResponse, ClientError> {
        self.post_json(&["v1", "agents", id, "interrupt"], req)
            .await
    }

    pub async fn stop(&self, id: &str, req: &StopRequest) -> Result<Agent, ClientError> {
        self.post_json(&["v1", "agents", id, "stop"], req).await
    }

    pub async fn resume(&self, id: &str, req: &ResumeRequest) -> Result<Agent, ClientError> {
        self.post_json(&["v1", "agents", id, "resume"], req).await
    }

    pub async fn renew(&self, id: &str, req: &RenewRequest) -> Result<Agent, ClientError> {
        self.post_json(&["v1", "agents", id, "renew"], req).await
    }

    pub async fn remove(&self, id: &str, query: &RemoveQuery) -> Result<(), ClientError> {
        let req = self
            .request(Method::DELETE, &["v1", "agents", id])?
            .query(query);
        self.send_unit(req).await
    }

    pub async fn transcript(
        &self,
        id: &str,
        since: Option<u64>,
        limit: Option<u32>,
    ) -> Result<Vec<TranscriptLine>, ClientError> {
        let query = TranscriptQuery { since, limit };
        self.get_json_query(&["v1", "agents", id, "transcript"], &query)
            .await
    }

    // ---------- messages ----------

    pub async fn list_messages(&self, query: &MessageQuery) -> Result<Vec<Message>, ClientError> {
        self.get_json_query(&["v1", "messages"], query).await
    }

    /// Returns one message per recipient: one for `human` or a single
    /// agent, or one per matching live agent for a `role:<name>` target.
    pub async fn send(&self, req: &SendRequest) -> Result<Vec<Message>, ClientError> {
        self.post_json(&["v1", "messages"], req).await
    }

    /// `POST /v1/incidents/notice` (human token): raises an incident through the daemon.
    pub async fn report_incident(&self, text: &str) -> Result<(), ClientError> {
        let _: serde_json::Value = self
            .post_json(
                &["v1", "incidents", "notice"],
                &IncidentNotice {
                    text: text.to_string(),
                },
            )
            .await?;
        Ok(())
    }

    /// `POST /v1/orchestrator/hold` (human token): the supervisor stops relaunching.
    pub async fn orchestrator_hold(
        &self,
        reason: Option<String>,
    ) -> Result<OrchestratorHold, ClientError> {
        self.post_json(
            &["v1", "orchestrator", "hold"],
            &HoldOrchestratorRequest { reason },
        )
        .await
    }

    /// `DELETE /v1/orchestrator/hold` (human token): `(released, config_held)`: a hold was
    /// cleared, and `autostart = false` in the machine config still keeps the orchestrator down.
    pub async fn orchestrator_release(&self) -> Result<(bool, bool), ClientError> {
        let req = self.request(Method::DELETE, &["v1", "orchestrator", "hold"])?;
        let v: serde_json::Value = self.send_json(req).await?;
        Ok((
            v["released"].as_bool().unwrap_or(false),
            v["config_held"].as_bool().unwrap_or(false),
        ))
    }

    /// `GET /v1/outbox/{id}`: where a message sent to another daemon has got to.
    pub async fn outbox_entry(&self, id: &str) -> Result<OutboxEntry, ClientError> {
        self.get_json(&["v1", "outbox", id]).await
    }

    /// `GET /v1/forward/{message_id}` (peer tokens): the state of a message forwarded here.
    pub async fn forward_state(&self, id: &str) -> Result<ForwardState, ClientError> {
        self.get_json(&["v1", "forward", id]).await
    }

    /// `GET /v1/recipients`: addresses this daemon's principals can send to.
    pub async fn recipients(&self) -> Result<Vec<Recipient>, ClientError> {
        self.get_json(&["v1", "recipients"]).await
    }

    /// `POST /v1/outbox`: queue mail for another daemon on this one.
    pub async fn send_outbox(&self, req: &OutboxSendRequest) -> Result<Queued, ClientError> {
        self.post_json(&["v1", "outbox"], req).await
    }

    /// `POST /v1/schedules`.
    pub async fn add_schedule(&self, req: &ScheduleAddRequest) -> Result<Schedule, ClientError> {
        self.post_json(&["v1", "schedules"], req).await
    }

    /// `GET /v1/schedules`: the caller's own (all of them for the human).
    pub async fn list_schedules(&self, all: bool) -> Result<Vec<Schedule>, ClientError> {
        self.get_json_query(&["v1", "schedules"], &ScheduleListQuery { all })
            .await
    }

    /// `DELETE /v1/schedules/{id}`.
    pub async fn remove_schedule(&self, id: &str) -> Result<(), ClientError> {
        let req = self.request(Method::DELETE, &["v1", "schedules", id])?;
        self.send_unit(req).await
    }

    /// `POST /v1/forward`: hand one message to the daemon this client points at (peer token).
    pub async fn forward(&self, req: &ForwardRequest) -> Result<ForwardAck, ClientError> {
        self.post_json(&["v1", "forward"], req).await
    }

    /// `POST /v1/watch/remote`: watch (or stop watching) a task on another project's daemon,
    /// through this daemon's peer token.
    pub async fn remote_watch(&self, req: &RemoteWatchRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "watch", "remote"], req).await
    }

    /// `POST /v1/submit/remote`: submit to another project's triage through this daemon.
    pub async fn remote_submit(&self, req: &RemoteSubmitRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "submit", "remote"], req).await
    }

    /// `POST /v1/forward/submit/ticket`: file a peer's principal's submission here (peer token).
    pub async fn peer_submit(&self, req: &PeerSubmitRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "forward", "submit", "ticket"], req)
            .await
    }

    /// `POST /v1/watch`: register a peer's principal as a watcher here (peer token).
    pub async fn peer_watch(&self, req: &PeerWatchRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "watch"], req).await
    }

    /// `POST /v1/hello`: tell the daemon this client points at that we are back (peer token).
    pub async fn hello(&self, req: &HelloRequest) -> Result<(), ClientError> {
        self.post_json::<serde_json::Value, _>(&["v1", "hello"], req)
            .await
            .map(|_| ())
    }

    /// `POST /v1/connect-back`: ask the daemon this client points at (a peer, peer token) to
    /// connect to `addr` and report whether it got through.
    pub async fn connect_back(&self, req: &ConnectBackRequest) -> Result<bool, ClientError> {
        self.post_json::<ConnectBackResponse, _>(&["v1", "connect-back"], req)
            .await
            .map(|r| r.reachable)
    }

    pub async fn mark_read(&self, id: &str) -> Result<Message, ClientError> {
        self.post_empty(&["v1", "messages", id, "read"]).await
    }

    pub async fn mark_unread(&self, id: &str) -> Result<Message, ClientError> {
        self.post_empty(&["v1", "messages", id, "unread"]).await
    }

    // ---------- events ----------

    pub async fn events(&self, query: &EventQuery) -> Result<Vec<Event>, ClientError> {
        self.get_json_query(&["v1", "events"], query).await
    }

    /// `GET /v1/events/stream?since=` as SSE, reconnecting transparently.
    ///
    /// The daemon's `events_stream` ends the SSE response cleanly (no error)
    /// whenever the broadcast channel lags or closes (see
    /// `bridle-daemon::server::events_stream`), so a long-lived consumer
    /// must reconnect on its own. This resumes with `since` set to the last
    /// seq actually yielded, after a short backoff, whether the inner
    /// stream ended in an `Err` or just stopped. The request isn't sent
    /// until the returned stream is first polled.
    pub fn events_stream(
        &self,
        since: Option<i64>,
    ) -> impl Stream<Item = Result<Event, ClientError>> + use<> {
        type EventStream = std::pin::Pin<Box<dyn Stream<Item = Result<Event, ClientError>> + Send>>;
        struct State {
            client: Client,
            cursor: Option<i64>,
            inner: Option<EventStream>,
        }
        let state = State {
            client: self.clone(),
            cursor: since,
            inner: None,
        };
        futures::stream::unfold(state, |mut st| async move {
            loop {
                if st.inner.is_none() {
                    match open_event_stream(st.client.clone(), st.cursor).await {
                        Ok(s) => st.inner = Some(Box::pin(s)),
                        Err(_) => {
                            tokio::time::sleep(RECONNECT_BACKOFF).await;
                            continue;
                        }
                    }
                }
                let next = st.inner.as_mut().expect("set above when None").next().await;
                match next {
                    Some(Ok(ev)) => {
                        st.cursor = Some(ev.seq);
                        return Some((Ok(ev), st));
                    }
                    Some(Err(_)) | None => {
                        st.inner = None;
                        tokio::time::sleep(RECONNECT_BACKOFF).await;
                    }
                }
            }
        })
    }
}

/// How long to wait before reissuing `GET /v1/events/stream` after the
/// previous attempt ended, so a persistently-down server doesn't spin hot.
const RECONNECT_BACKOFF: std::time::Duration = std::time::Duration::from_millis(500);

async fn open_event_stream(
    client: Client,
    since: Option<i64>,
) -> Result<impl Stream<Item = Result<Event, ClientError>> + use<>, ClientError> {
    let mut req = client.request(Method::GET, &["v1", "events", "stream"])?;
    if let Some(s) = since {
        req = req.query(&[("since", s)]);
    }
    let resp = req.send().await.map_err(map_send_err)?;
    let status = resp.status();
    if !status.is_success() {
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ClientError::Decode(e.to_string()))?;
        return Err(parse_api_error(status, &bytes));
    }
    let byte_stream: std::pin::Pin<Box<dyn Stream<Item = Result<Bytes, ClientError>> + Send>> =
        Box::pin(resp.bytes_stream().map(|r| r.map_err(map_send_err)));
    Ok(sse::parse_event_stream(byte_stream))
}

impl Client {
    // ---------- usage / tokens / shutdown ----------

    pub async fn usage(&self) -> Result<Usage, ClientError> {
        self.get_json(&["v1", "usage"]).await
    }

    pub async fn usage_breakdown(
        &self,
        query: &UsageBreakdownQuery,
    ) -> Result<UsageBreakdown, ClientError> {
        self.get_json_query(&["v1", "usage", "breakdown"], query)
            .await
    }

    /// `GET /v1/usage/agents`: the agent instances (live and removed) with usage in the period.
    pub async fn usage_instances(
        &self,
        query: &UsageInstancesQuery,
    ) -> Result<Vec<UsageInstance>, ClientError> {
        self.get_json_query(&["v1", "usage", "agents"], query).await
    }

    /// `GET /v1/usage/groups`: a period's usage by role, name and session, with share estimates.
    pub async fn usage_groups(&self, query: &UsageGroupsQuery) -> Result<UsageGroups, ClientError> {
        self.get_json_query(&["v1", "usage", "groups"], query).await
    }

    /// `GET /v1/usage/agents/{agent_id}/series`: one instance's usage by hour or day.
    pub async fn usage_series(
        &self,
        agent_id: &str,
        query: &UsageSeriesQuery,
    ) -> Result<UsageSeries, ClientError> {
        self.get_json_query(&["v1", "usage", "agents", agent_id, "series"], query)
            .await
    }

    /// `GET /v1/usage/sessions`: every session with usage in the period.
    pub async fn usage_sessions(
        &self,
        query: &UsageSessionsQuery,
    ) -> Result<UsageSessions, ClientError> {
        self.get_json_query(&["v1", "usage", "sessions"], query)
            .await
    }

    /// `GET /v1/usage/sessions/{agent_id}/{session_id}/turns`: the context growth line.
    pub async fn usage_session_turns(
        &self,
        agent_id: &str,
        session_id: &str,
    ) -> Result<Vec<UsageSessionTurn>, ClientError> {
        self.get_json(&["v1", "usage", "sessions", agent_id, session_id, "turns"])
            .await
    }

    /// `GET /v1/usage/history`: a window's rate-limit readings, oldest first.
    pub async fn usage_history(
        &self,
        query: &UsageHistoryQuery,
    ) -> Result<Vec<RateLimitPoint>, ClientError> {
        self.get_json_query(&["v1", "usage", "history"], query)
            .await
    }

    /// `GET /v1/usage/periods`: the weeks, days and five-hour windows of the rate-limit history.
    pub async fn usage_periods(
        &self,
        query: &UsagePeriodsQuery,
    ) -> Result<UsagePeriods, ClientError> {
        self.get_json_query(&["v1", "usage", "periods"], query)
            .await
    }

    /// `GET /v1/interactions`: this machine's prompt log, oldest first. `human` and local
    /// readers only.
    pub async fn interactions(
        &self,
        query: &InteractionsQuery,
    ) -> Result<Vec<Interaction>, ClientError> {
        self.get_json_query(&["v1", "interactions"], query).await
    }

    /// `POST /v1/handovers`: any principal; the note is keyed by the caller's own identity.
    pub async fn write_handover(&self, body: &str) -> Result<Handover, ClientError> {
        let req = WriteHandoverRequest {
            body: body.to_string(),
        };
        self.post_json(&["v1", "handovers"], &req).await
    }

    /// `GET /v1/handovers`: newest first; `role` limits it to one identity's notes.
    pub async fn list_handovers(&self, role: Option<&str>) -> Result<Vec<Handover>, ClientError> {
        self.get_json_query(&["v1", "handovers"], &[("role", role)])
            .await
    }

    /// `GET /v1/handovers/latest`: the newest note (of `role`, if given), if any.
    pub async fn latest_handover(
        &self,
        role: Option<&str>,
    ) -> Result<Option<Handover>, ClientError> {
        self.get_json_query(&["v1", "handovers", "latest"], &[("role", role)])
            .await
    }

    /// `GET /v1/handovers/{id}`.
    pub async fn get_handover(&self, id: &str) -> Result<Handover, ClientError> {
        self.get_json(&["v1", "handovers", id]).await
    }

    /// `GET /v1/orchestrator/wake`: holds until a wake is pending (or `timeout_secs`, default
    /// 25 minutes, are up, answering empty). `external:orchestrator` only.
    pub async fn orchestrator_wake(
        &self,
        timeout_secs: Option<u64>,
    ) -> Result<WakeResponse, ClientError> {
        self.get_json_query(
            &["v1", "orchestrator", "wake"],
            &OrchestratorWakeQuery { timeout_secs },
        )
        .await
    }

    /// `GET /v1/wake`: holds until the daemon decides `query.principal` should wake; empty
    /// when `timeout_secs` ran out first. The caller must be that principal (or the human).
    pub async fn principal_wake(
        &self,
        query: &PrincipalWakeQuery,
    ) -> Result<PrincipalWakeResponse, ClientError> {
        self.get_json_query(&["v1", "wake"], query).await
    }

    /// `GET /v1/wake/status`: whether a wait is open (see [`WakeStatusQuery`]).
    pub async fn wake_status(
        &self,
        query: &WakeStatusQuery,
    ) -> Result<WakeStatusResponse, ClientError> {
        self.get_json_query(&["v1", "wake", "status"], query).await
    }

    /// `POST /v1/wake/stop`: end open waits (see [`StopWakeRequest`]).
    pub async fn stop_wake(&self, req: &StopWakeRequest) -> Result<StopWakeResponse, ClientError> {
        self.post_json(&["v1", "wake", "stop"], req).await
    }

    /// `POST /v1/orchestrator/handover`: the orchestrator has written its state; the daemon
    /// stops the session and relaunches it. Human and `external:orchestrator` only.
    pub async fn handover_done(&self) -> Result<HandoverDone, ClientError> {
        self.post_empty(&["v1", "orchestrator", "handover"]).await
    }

    /// `POST /v1/sessions`: register an interactive session, or update the one with this pid.
    pub async fn session_register(
        &self,
        req: &SessionRegister,
    ) -> Result<SessionInfo, ClientError> {
        self.post_json(&["v1", "sessions"], req).await
    }

    /// `POST /v1/sessions/end`.
    pub async fn session_end(&self, pid: i32) -> Result<(), ClientError> {
        let _: serde_json::Value = self
            .post_json(&["v1", "sessions", "end"], &SessionEnd { pid })
            .await?;
        Ok(())
    }

    /// `POST /v1/sessions/keep`: carry on past the session's current step.
    pub async fn session_keep(&self, identity: &str) -> Result<(), ClientError> {
        let _: serde_json::Value = self
            .post_json(
                &["v1", "sessions", "keep"],
                &SessionKeep {
                    identity: identity.to_string(),
                },
            )
            .await?;
        Ok(())
    }

    /// `POST /v1/review/now`.
    pub async fn review_now(
        &self,
        req: &ReviewNowRequest,
    ) -> Result<ReviewNowResponse, ClientError> {
        self.post_json(&["v1", "review", "now"], req).await
    }

    /// `POST /v1/review/add`.
    pub async fn review_add(
        &self,
        req: &ReviewAddRequest,
    ) -> Result<ReviewAddResponse, ClientError> {
        self.post_json(&["v1", "review", "add"], req).await
    }

    /// `GET /v1/documents?q=` (human token): repo-relative document paths, best first.
    pub async fn search_documents(&self, q: &str) -> Result<DocumentMatches, ClientError> {
        self.get_json_query(&["v1", "documents"], &SearchQuery { q: q.to_string() })
            .await
    }

    /// `GET /v1/documents/{path}` (human token).
    pub async fn read_document(&self, path: &str) -> Result<Document, ClientError> {
        let segments = document_segments(path);
        self.get_json(&segments).await
    }

    /// `PUT /v1/documents/{path}` (human token): the whole file plus the hash it was read at.
    pub async fn write_document(
        &self,
        path: &str,
        req: &DocumentWrite,
    ) -> Result<DocumentSaved, ClientError> {
        let segments = document_segments(path);
        let req = self.request(Method::PUT, &segments)?.json(req);
        self.send_json(req).await
    }

    /// `POST /v1/links/resolve` (human token).
    pub async fn resolve_links(&self, targets: &[String]) -> Result<ResolvedLinks, ClientError> {
        let req = LinkResolveRequest {
            targets: targets.to_vec(),
        };
        self.post_json(&["v1", "links", "resolve"], &req).await
    }

    /// `GET /v1/specs` (human token).
    pub async fn specs(&self) -> Result<ProjectSpecs, ClientError> {
        self.get_json(&["v1", "specs"]).await
    }

    /// `GET /v1/sessions`.
    pub async fn sessions(&self) -> Result<Vec<SessionInfo>, ClientError> {
        self.get_json(&["v1", "sessions"]).await
    }

    pub async fn budget(&self) -> Result<BudgetStatus, ClientError> {
        self.get_json(&["v1", "budget"]).await
    }

    pub async fn budget_hold(&self, req: &BudgetHoldRequest) -> Result<BudgetStatus, ClientError> {
        self.post_json(&["v1", "budget", "hold"], req).await
    }

    pub async fn budget_release(&self) -> Result<BudgetStatus, ClientError> {
        self.post_empty(&["v1", "budget", "release"]).await
    }

    pub async fn budget_override(
        &self,
        req: &BudgetOverrideRequest,
    ) -> Result<BudgetStatus, ClientError> {
        self.post_json(&["v1", "budget", "override"], req).await
    }

    pub async fn budget_override_clear(&self) -> Result<BudgetStatus, ClientError> {
        self.post_empty(&["v1", "budget", "override", "clear"])
            .await
    }

    pub async fn budget_max_workers(
        &self,
        req: &MaxWorkersRequest,
    ) -> Result<BudgetStatus, ClientError> {
        self.post_json(&["v1", "budget", "max-workers"], req).await
    }

    pub async fn create_token(
        &self,
        req: &TokenCreateRequest,
    ) -> Result<TokenCreated, ClientError> {
        self.post_json(&["v1", "tokens"], req).await
    }

    pub async fn create_peer_token(
        &self,
        req: &PeerTokenCreateRequest,
    ) -> Result<TokenCreated, ClientError> {
        self.post_json(&["v1", "tokens", "peer"], req).await
    }

    pub async fn list_tokens(&self) -> Result<Vec<TokenInfo>, ClientError> {
        self.get_json(&["v1", "tokens"]).await
    }

    pub async fn revoke_token(&self, name: &str) -> Result<(), ClientError> {
        let req = self.request(Method::DELETE, &["v1", "tokens", name])?;
        self.send_unit(req).await
    }

    // ---------- tasks ----------

    pub async fn list_tasks(&self) -> Result<Vec<Ticket>, ClientError> {
        self.get_json(&["v1", "tickets"]).await
    }

    /// `GET /v1/tickets` undecoded, for a caller that must survive a ticket kind or state this
    /// build doesn't know (the mail digest): decode each item itself.
    pub async fn list_tasks_raw(&self) -> Result<Vec<serde_json::Value>, ClientError> {
        self.get_json(&["v1", "tickets"]).await
    }

    /// `GET /v1/tickets?ready=true` (roles-and-lifecycle.md, "ready is computed").
    pub async fn ready_tasks(&self) -> Result<Vec<Ticket>, ClientError> {
        let query = TicketQuery {
            ready: Some(true),
            ..Default::default()
        };
        self.get_json_query(&["v1", "tickets"], &query).await
    }

    /// `GET /v1/tickets?top_tier=true`: just the highest queue tier with a
    /// startable task (roles-and-lifecycle.md, "the queue").
    pub async fn top_tier_ready_tasks(&self) -> Result<Vec<Ticket>, ClientError> {
        let query = TicketQuery {
            top_tier: Some(true),
            ..Default::default()
        };
        self.get_json_query(&["v1", "tickets"], &query).await
    }

    /// `GET /v1/tickets?claimed_by=...`; `claimed_by` may be `me`, `human`, an
    /// agent name, or a full `PrincipalId`.
    pub async fn list_tasks_claimed_by(
        &self,
        claimed_by: &str,
    ) -> Result<Vec<Ticket>, ClientError> {
        let query = TicketQuery {
            claimed_by: Some(claimed_by.to_string()),
            ..Default::default()
        };
        self.get_json_query(&["v1", "tickets"], &query).await
    }

    /// `GET /v1/tickets?component=...`: tasks naming `component` or a descendant.
    pub async fn list_tasks_component(&self, component: &str) -> Result<Vec<Ticket>, ClientError> {
        let query = TicketQuery {
            component: Some(component.to_string()),
            ..Default::default()
        };
        self.get_json_query(&["v1", "tickets"], &query).await
    }

    /// Search for tasks by words in title, body, or summary (all words must match, case-insensitive).
    pub async fn search_tasks(&self, words: &[&str]) -> Result<Vec<Ticket>, ClientError> {
        let all_tasks = self.list_tasks().await?;
        let search_words: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
        let filtered_tasks: Vec<Ticket> = all_tasks
            .into_iter()
            .filter(|task| {
                let title_lower = task.title.to_lowercase();
                let body_lower = task.body.to_lowercase();
                let summary_lower = task.summary.as_ref().map(|s| s.to_lowercase());
                search_words.iter().all(|word| {
                    title_lower.contains(word)
                        || body_lower.contains(word)
                        || summary_lower.as_ref().is_some_and(|s| s.contains(word))
                })
            })
            .collect();
        Ok(filtered_tasks)
    }

    pub async fn new_task(&self, req: &NewTicketRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets"], req).await
    }

    pub async fn submit_task(&self, req: &SubmitTicketRequest) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", "submit"], req).await
    }

    pub async fn get_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.get_json(&["v1", "tickets", id]).await
    }

    pub async fn edit_task(
        &self,
        id: &str,
        req: &EditTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.patch_json(&["v1", "tickets", id], req).await
    }

    pub async fn drop_task(
        &self,
        id: &str,
        req: &DropTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "drop"], req).await
    }

    pub async fn done_task(
        &self,
        id: &str,
        req: &DoneTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "done"], req).await
    }

    pub async fn set_task_summary(
        &self,
        id: &str,
        req: &SetSummaryRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "summary"], req).await
    }

    pub async fn set_task_priority(
        &self,
        id: &str,
        req: &SetPriorityRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "priority"], req)
            .await
    }

    pub async fn set_task_kind(
        &self,
        id: &str,
        req: &SetKindRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "kind"], req).await
    }

    pub async fn set_task_impact(
        &self,
        id: &str,
        req: &SetImpactRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "impact"], req).await
    }

    pub async fn impact_check(
        &self,
        req: &ImpactCheckRequest,
    ) -> Result<ImpactReport, ClientError> {
        self.post_json(&["v1", "impact", "check"], req).await
    }

    pub async fn land_task(&self, id: &str, req: &LandRequest) -> Result<LandResult, ClientError> {
        self.post_json(&["v1", "tickets", id, "land"], req).await
    }

    pub async fn push(&self) -> Result<PushResult, ClientError> {
        self.post_json(&["v1", "push"], &serde_json::json!({}))
            .await
    }

    pub async fn probe(&self, req: &ProbeRequest) -> Result<ProbeResult, ClientError> {
        self.post_json(&["v1", "probe"], req).await
    }

    pub async fn list_conflicts(&self) -> Result<Vec<Conflict>, ClientError> {
        self.get_json(&["v1", "conflicts"]).await
    }

    pub async fn resolve_conflict(
        &self,
        id: &str,
        req: &ResolveConflictRequest,
    ) -> Result<Conflict, ClientError> {
        self.post_json(&["v1", "conflicts", id, "resolve"], req)
            .await
    }

    pub async fn alloc_port(&self, req: &AllocPortRequest) -> Result<PortAllocation, ClientError> {
        self.post_json(&["v1", "ports"], req).await
    }

    pub async fn list_ports(&self) -> Result<Vec<PortAllocation>, ClientError> {
        self.get_json(&["v1", "ports"]).await
    }

    /// Returns the allocation that was released.
    pub async fn release_port(&self, port: u16) -> Result<PortAllocation, ClientError> {
        self.post_empty(&["v1", "ports", &port.to_string(), "release"])
            .await
    }

    /// `planned` -> `held`. A 409 means the task isn't `planned`.
    pub async fn hold_task(
        &self,
        id: &str,
        req: &HoldTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "hold"], req).await
    }

    /// `held` -> `planned`.
    pub async fn unhold_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "unhold"]).await
    }

    /// `claimed` or `planned` -> `built`.
    pub async fn built_task(
        &self,
        id: &str,
        req: &BuiltTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "built"], req).await
    }

    /// Merges a stage writer's branch to the integration branch (br-upxq).
    pub async fn stage_land(
        &self,
        id: &str,
        req: &crate::types::StageLandRequest,
    ) -> Result<crate::types::StageLandResult, ClientError> {
        self.post_json(&["v1", "tickets", id, "stage-land"], req)
            .await
    }

    /// `built` -> `planned`.
    pub async fn send_back_task(
        &self,
        id: &str,
        req: &SendBackTicketRequest,
    ) -> Result<Ticket, ClientError> {
        self.post_json(&["v1", "tickets", id, "send-back"], req)
            .await
    }

    pub async fn reopen_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "reopen"]).await
    }

    /// `pending` -> `open`. A 409 means the task isn't `pending`.
    pub async fn ready_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "ready"]).await
    }

    /// `open` -> `planned`. A 409 means the task isn't `open`.
    pub async fn plan_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "plan"]).await
    }

    pub async fn ask_question(
        &self,
        id: &str,
        body: &str,
        to: Option<&str>,
    ) -> Result<Ticket, ClientError> {
        self.post_json(
            &["v1", "tickets", id, "ask"],
            &AskQuestionRequest {
                body: body.to_string(),
                to: to.map(str::to_string),
            },
        )
        .await
    }

    pub async fn answer_question(&self, id: &str, body: &str) -> Result<Ticket, ClientError> {
        self.post_json(
            &["v1", "tickets", id, "answer"],
            &AnswerQuestionRequest {
                body: body.to_string(),
            },
        )
        .await
    }

    pub async fn note_task(&self, id: &str, body: &str) -> Result<Ticket, ClientError> {
        self.note_task_for(id, body, false).await
    }

    /// [`Self::note_task`] recorded as the human's words, relayed by the caller (br-ggbx).
    pub async fn note_task_for(
        &self,
        id: &str,
        body: &str,
        for_human: bool,
    ) -> Result<Ticket, ClientError> {
        self.post_json(
            &["v1", "tickets", id, "note"],
            &NoteTicketRequest {
                body: body.to_string(),
                for_human,
            },
        )
        .await
    }

    /// Sets the hot fix urgent override mark (skips the settle period), recording `reason`.
    pub async fn hot_fix_urgent_override(
        &self,
        id: &str,
        reason: &str,
    ) -> Result<Ticket, ClientError> {
        self.post_json(
            &["v1", "tickets", id, "hot-fix-urgent-override"],
            &HotFixOverrideRequest {
                reason: reason.to_string(),
            },
        )
        .await
    }

    pub async fn list_open_questions(&self) -> Result<Vec<OpenQuestion>, ClientError> {
        self.get_json(&["v1", "questions"]).await
    }

    /// Claims a ready task for the caller: `planned` -> `claimed`. A 409
    /// means the task isn't ready to claim (not planned, blocked, or
    /// already claimed).
    pub async fn claim_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "claim"]).await
    }

    /// Releases the caller's own claim: `claimed` -> `planned`. A 409 means
    /// the caller isn't the current claimant, including if the task isn't
    /// claimed at all.
    /// The calling principal starts watching the task (a no-op if it already does).
    pub async fn watch_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "watch"]).await
    }

    /// The calling principal stops watching the task.
    pub async fn unwatch_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "unwatch"]).await
    }

    pub async fn release_task(&self, id: &str) -> Result<Ticket, ClientError> {
        self.post_empty(&["v1", "tickets", id, "release"]).await
    }

    // ---------- queue ----------

    pub async fn get_queue(&self) -> Result<Queue, ClientError> {
        self.get_json(&["v1", "queue"]).await
    }

    /// PM-only (and human): 403 for anyone else (roles-and-lifecycle.md,
    /// "the queue").
    pub async fn set_queue(&self, tiers: Vec<Vec<String>>) -> Result<Queue, ClientError> {
        self.post_json(&["v1", "queue"], &SetQueueRequest { tiers })
            .await
    }

    /// PM-only (and human), same as [`Client::set_queue`].
    pub async fn add_queue_tier(&self, tasks: Vec<String>) -> Result<Queue, ClientError> {
        self.post_json(&["v1", "queue", "tiers"], &AddQueueTierRequest { tasks })
            .await
    }

    /// `POST /v1/migrations`: record an applied project migration as an event.
    pub async fn record_migration(
        &self,
        rec: &crate::types::MigrationRecord,
    ) -> Result<(), ClientError> {
        let _: serde_json::Value = self.post_json(&["v1", "migrations"], rec).await?;
        Ok(())
    }

    // ---------- edges ----------

    pub async fn list_edges(&self) -> Result<Vec<Edge>, ClientError> {
        self.get_json(&["v1", "edges"]).await
    }

    pub async fn add_edge(&self, req: &NewEdgeRequest) -> Result<Edge, ClientError> {
        self.post_json(&["v1", "edges"], req).await
    }

    pub async fn remove_edge(&self, query: &RemoveEdgeQuery) -> Result<(), ClientError> {
        let req = self.request(Method::DELETE, &["v1", "edges"])?.query(query);
        self.send_unit(req).await
    }

    /// `POST /v1/project/hold`.
    pub async fn hold_project(&self, on: bool) -> Result<(), ClientError> {
        let _: HoldRequest = self
            .post_json(&["v1", "project", "hold"], &HoldRequest { on })
            .await?;
        Ok(())
    }

    /// A plain restart answers once the daemon has drained and decided to go, which can take as
    /// long as the running turns; use a client with no timeout.
    pub async fn restart(&self, req: &RestartRequest) -> Result<RestartResponse, ClientError> {
        self.post_json(&["v1", "restart"], req).await
    }

    pub async fn restart_hold(
        &self,
        req: &RestartHoldRequest,
    ) -> Result<RestartHoldResponse, ClientError> {
        self.post_json(&["v1", "restart", "hold"], req).await
    }

    /// `None` when the daemon is older than the reply body and answered 204.
    pub async fn shutdown(&self) -> Result<Option<ShutdownResponse>, ClientError> {
        let resp = self
            .request(Method::POST, &["v1", "shutdown"])?
            .send()
            .await
            .map_err(map_send_err)?;
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ClientError::Decode(e.to_string()))?;
        if !status.is_success() {
            return Err(parse_api_error(status, &bytes));
        }
        if bytes.is_empty() {
            return Ok(None);
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| ClientError::Decode(e.to_string()))
    }

    /// `bridle daemon rebuild`: reconstructs `tasks`/`edges`/`open_questions` from
    /// the project's state branch. Human-only; fails if the database
    /// already has rows in any of those tables.
    /// With `from_origin`, first fetches `origin/bridle/state` (fast-forward only; never
    /// overwrites a local branch) and says what happened in the response.
    pub async fn rebuild(
        &self,
        from_origin: bool,
    ) -> Result<crate::types::RebuildResponse, ClientError> {
        let mut req = self.request(Method::POST, &["v1", "rebuild"])?;
        if from_origin {
            req = req.query(&[("from_origin", "true")]);
        }
        self.send_json(req).await
    }

    /// `bridle statusline`'s only network call. Build the client with
    /// [`Client::new_with_timeout`] so this never hangs the human's prompt.
    pub async fn report_statusline(&self, report: &StatusLineReport) -> Result<(), ClientError> {
        let req = self
            .request(Method::POST, &["v1", "statusline"])?
            .json(report);
        self.send_unit(req).await
    }
}

/// Sends `req`; a `/v1/tickets/...` request that hits a daemon from before the rename (an unmatched
/// route: 404 with an empty body, where a real "not found" carries a JSON error) is retried on the
/// old `/v1/tasks/...` path. Goes with the old-path routes, one release (22ab step 9).
async fn send_with_old_path_fallback(
    req: RequestBuilder,
) -> Result<reqwest::Response, ClientError> {
    let retry = req.try_clone();
    let resp = req.send().await.map_err(map_send_err)?;
    let Some(retry) = retry else { return Ok(resp) };
    if resp.status() != reqwest::StatusCode::NOT_FOUND || resp.content_length() != Some(0) {
        return Ok(resp);
    }
    let Ok(mut built) = retry.build() else {
        return Ok(resp);
    };
    if !built.url().path().starts_with("/v1/tickets") {
        return Ok(resp);
    }
    let old = built.url().path().replacen("/v1/tickets", "/v1/tasks", 1);
    built.url_mut().set_path(&old);
    let client = reqwest::Client::new();
    client.execute(built).await.map_err(map_send_err)
}

fn map_send_err(e: reqwest::Error) -> ClientError {
    if e.is_connect() || e.is_timeout() {
        ClientError::Unreachable(e.to_string())
    } else {
        ClientError::Other(e.to_string())
    }
}

fn parse_api_error(status: StatusCode, body: &[u8]) -> ClientError {
    match serde_json::from_slice::<ApiErrorResponse>(body) {
        Ok(e) => ClientError::Api {
            status: status.as_u16(),
            code: e.error.code,
            message: e.error.message,
        },
        Err(_) => {
            let text = String::from_utf8_lossy(body);
            let message = if text.trim().is_empty() {
                format!("empty reply, HTTP {status}")
            } else {
                text.into_owned()
            };
            ClientError::Api {
                status: status.as_u16(),
                code: "unknown".to_string(),
                message,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use axum::Json;
    use axum::extract::State;
    use axum::response::sse::{Event as AxumSseEvent, Sse};
    use axum::routing::{get, post};
    use futures::StreamExt;
    use serde_json::json;
    use tokio::net::TcpListener;

    use super::*;
    use crate::types::{AgentState, ErrorBody, PrincipalKind};

    async fn spawn_test_server(app: axum::Router) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        addr
    }

    #[tokio::test]
    async fn unmatched_route_names_the_daemon_and_its_version() {
        let app = axum::Router::new().route(
            "/v1/health",
            get(|| async { Json(json!({"ok": true, "version": "0.6.1", "agent_count": 0})) }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        let err = client
            .post_empty::<serde_json::Value>(&["v1", "tickets", "x", "built"])
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("(version 0.6.1)"), "{msg}");
        assert!(msg.contains("upgrade it"), "{msg}");
        assert!(msg.contains(&addr.to_string()), "{msg}");
    }

    #[test]
    fn empty_error_body_is_never_bare() {
        let msg = parse_api_error(StatusCode::BAD_GATEWAY, b"").to_string();
        assert!(msg.contains("502"), "{msg}");
    }

    #[tokio::test]
    async fn health_ok() {
        let app = axum::Router::new().route(
            "/v1/health",
            get(|| async { Json(json!({"ok": true, "version": "0.1.0", "agent_count": 2})) }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        let health = client.health().await.unwrap();
        assert!(health.ok);
        assert_eq!(health.version, "0.1.0");
        assert_eq!(health.agent_count, 2);
    }

    #[tokio::test]
    async fn list_agents_returns_a_json_array() {
        let app = axum::Router::new().route(
            "/v1/agents",
            get(|| async {
                Json(json!([{
                    "id": "a-1", "name": "w1", "role": "worker", "state": "idle",
                    "model": "sonnet", "session_id": "s-1", "pid": null, "cwd": "/ws/wt/w1",
                    "worktree": "/ws/wt/w1", "branch": "bridle/w1",
                    "created_at": "2026-09-27T00:00:00Z", "updated_at": "2026-09-27T00:00:00Z",
                    "last_event_at": null, "turns": 0, "turn_started_at": null,
                    "cost_usd_total": 0.0, "exit": null, "created_by": "human",
                    "held_messages": 0, "unacked_messages": 0
                }]))
            }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        let agents = client.list_agents().await.unwrap();
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].id, "a-1");
        assert_eq!(agents[0].state, AgentState::Idle);
    }

    #[tokio::test]
    async fn sends_bearer_token() {
        let app = axum::Router::new().route(
            "/v1/status",
            get(|headers: axum::http::HeaderMap| async move {
                let auth = headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default();
                assert_eq!(auth, "Bearer secret-token");
                Json(json!({
                    "daemon": {
                        "project": "demo", "workspace": "/ws", "repo": "/ws/repo",
                        "url": "http://x", "pid": 1, "started_at": "2026-09-27T00:00:00Z",
                        "version": "0.1.0"
                    },
                    "principal": "human",
                    "agents_by_state": {},
                    "unread_human_messages": 0,
                    "rate_limits": []
                }))
            }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), Some("secret-token".to_string()));
        let status = client.status().await.unwrap();
        assert_eq!(status.principal, "human");
        let _ = PrincipalKind::Human; // keep import used across cfg combos
    }

    #[tokio::test]
    async fn api_error_is_decoded_from_error_body() {
        let app = axum::Router::new().route(
            "/v1/agents/missing",
            get(|| async {
                (
                    axum::http::StatusCode::NOT_FOUND,
                    Json(json!({"error": {"code": "not_found", "message": "no such agent"}})),
                )
            }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        let err = client.get_agent("missing").await.unwrap_err();
        match err {
            ClientError::Api {
                status,
                code,
                message,
            } => {
                assert_eq!(status, 404);
                assert_eq!(code, "not_found");
                assert_eq!(message, "no such agent");
            }
            other => panic!("expected ClientError::Api, got {other:?}"),
        }
        // Exercise the ErrorBody type directly too, so it's covered here.
        let body: ErrorBody = serde_json::from_value(json!({"code": "x", "message": "y"})).unwrap();
        assert_eq!(body.code, "x");
    }

    #[tokio::test]
    async fn unreachable_when_nothing_is_listening() {
        // Reserve a port, then drop the listener so nothing answers on it.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let client = Client::new(format!("http://{addr}"), None);
        let err = client.health().await.unwrap_err();
        assert!(
            matches!(err, ClientError::Unreachable(_)),
            "expected Unreachable, got {err:?}"
        );
    }

    #[tokio::test]
    async fn remove_sends_query_params() {
        let app = axum::Router::new().route(
            "/v1/agents/w1",
            axum::routing::delete(
                |axum::extract::Query(q): axum::extract::Query<RemoveQuery>| async move {
                    assert!(q.force);
                    assert!(!q.delete_branch);
                    axum::http::StatusCode::NO_CONTENT
                },
            ),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        client
            .remove(
                "w1",
                &RemoveQuery {
                    force: true,
                    delete_branch: false,
                },
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn events_stream_parses_sse_from_a_real_server() {
        #[derive(Clone)]
        struct AppState;

        async fn stream_handler(
            State(_): State<AppState>,
        ) -> Sse<impl futures::Stream<Item = Result<AxumSseEvent, std::convert::Infallible>>>
        {
            let events = vec![
                json!({"seq": 1, "ts": "2026-09-27T00:00:00Z", "kind": "agent.text", "actor": "human", "agent": null, "data": {}}),
                json!({"seq": 2, "ts": "2026-09-27T00:00:01Z", "kind": "agent.text", "actor": "human", "agent": null, "data": {}}),
            ];
            let stream = futures::stream::iter(
                events
                    .into_iter()
                    .map(|e| Ok(AxumSseEvent::default().data(e.to_string()))),
            );
            Sse::new(stream)
        }

        let app = axum::Router::new()
            .route("/v1/events/stream", get(stream_handler))
            .with_state(AppState);
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);

        let events: Vec<_> = client.events_stream(None).take(2).collect().await;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].as_ref().unwrap().seq, 1);
        assert_eq!(events[1].as_ref().unwrap().seq, 2);
    }

    #[tokio::test]
    async fn events_stream_reconnects_after_the_server_closes_the_stream() {
        #[derive(Clone)]
        struct AppState {
            calls: std::sync::Arc<std::sync::atomic::AtomicU32>,
        }

        async fn stream_handler(
            State(state): State<AppState>,
            axum::extract::Query(q): axum::extract::Query<
                std::collections::HashMap<String, String>,
            >,
        ) -> Sse<impl futures::Stream<Item = Result<AxumSseEvent, std::convert::Infallible>>>
        {
            let call = state
                .calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let since: i64 = q.get("since").and_then(|s| s.parse().ok()).unwrap_or(0);
            // First connection: two events, then the stream ends cleanly
            // (as the daemon does on lag/close), with no error. A
            // reconnecting client resumes with `since` set to the last seq
            // it yielded, so the second call should only be asked for
            // events after seq 2.
            let events: Vec<serde_json::Value> = if call == 0 {
                vec![
                    json!({"seq": 1, "ts": "2026-09-27T00:00:00Z", "kind": "agent.text", "actor": "human", "agent": null, "data": {}}),
                    json!({"seq": 2, "ts": "2026-09-27T00:00:01Z", "kind": "agent.text", "actor": "human", "agent": null, "data": {}}),
                ]
            } else {
                assert_eq!(
                    since, 2,
                    "reconnect should resume from the last seq yielded"
                );
                vec![
                    json!({"seq": 3, "ts": "2026-09-27T00:00:02Z", "kind": "agent.text", "actor": "human", "agent": null, "data": {}}),
                ]
            };
            let stream = futures::stream::iter(
                events
                    .into_iter()
                    .map(|e| Ok(AxumSseEvent::default().data(e.to_string()))),
            );
            Sse::new(stream)
        }

        let state = AppState {
            calls: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };
        let app = axum::Router::new()
            .route("/v1/events/stream", get(stream_handler))
            .with_state(state);
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);

        let events: Vec<_> = client.events_stream(None).take(3).collect().await;
        let seqs: Vec<i64> = events.into_iter().map(|e| e.unwrap().seq).collect();
        assert_eq!(seqs, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn spawn_posts_body_and_returns_agent() {
        let app = axum::Router::new().route(
            "/v1/agents",
            post(|Json(body): Json<SpawnRequest>| async move {
                assert_eq!(body.role, "worker");
                Json(json!({
                    "id": "a-2", "name": "w2", "role": "worker", "state": "starting",
                    "model": "sonnet", "session_id": "s-2", "pid": null, "cwd": "/ws/wt/w2",
                    "worktree": "/ws/wt/w2", "branch": "bridle/w2",
                    "created_at": "2026-09-27T00:00:00Z", "updated_at": "2026-09-27T00:00:00Z",
                    "last_event_at": null, "turns": 0, "turn_started_at": null,
                    "cost_usd_total": 0.0, "exit": null, "created_by": "human",
                    "held_messages": 0, "unacked_messages": 0
                }))
            }),
        );
        let addr = spawn_test_server(app).await;
        let client = Client::new(format!("http://{addr}"), None);
        let agent = client
            .spawn(&SpawnRequest {
                role: "worker".to_string(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(agent.id, "a-2");
    }
}
