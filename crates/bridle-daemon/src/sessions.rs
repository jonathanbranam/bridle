//! Interactive sessions (advisors) registered by `bridle session advisor` (ticket jttf): the
//! daemon knows each running one, reads its context file and reports tokens per session.
//! The registry is kept in the daemon's state directory (`sessions.json`, beside its database: daemons share `$BRIDLE_HOME`),
//! rewritten on every change and read at
//! start, so a daemon restart (self-upgrade) forgets nobody; the tick drops entries whose process
//! is gone, start time included, so a reused pid isn't adopted. Stopgap until the seats table
//! (gtzx).
//!
//! The steps are `[sessions] warn` (150k, 200k, 250k, 300k): warn, hand over and restart yourself,
//! the normal ceiling, the hard limit. Reaching a step emits `session.context` and messages the session and
//! the human (through `external:aide`), once until the reading drops (/compact, /clear); a
//! reading that jumps several steps announces only the highest. The human's override
//! ([`Sessions::keep`]) is recorded and the next step asks again; the hard limit has none: it
//! runs `bridle session restart` (a handover first, a fresh start if the note never comes).

use std::path::PathBuf;
use std::sync::Mutex;

use bridle_api::types::{
    MessageKind, MessageState, SessionEnd, SessionInfo, SessionRegister, When, event_kind,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::{SessionSteps, SessionsConfig};
use crate::events::Emitter;
use crate::store::{NewMessage, RecipientKind, Store};

/// The principal the human's warnings go to.
pub(crate) const AIDE: &str = "external:aide";

/// The shared advisor principal: where mail for a remote-machine named advisor goes.
pub const ADVISOR: &str = "external:advisor";

/// `body` marked as meant for the named advisor, for the shared inbox.
pub fn originally_for(name: &str, body: &str) -> String {
    format!("(originally for advisor/{name})\n{body}")
}

#[derive(Serialize, Deserialize)]
struct Entry {
    info: SessionInfo,
    pid_start: String,
    fired: [bool; 4],
    /// The human said to carry on past the last step that fired.
    kept: bool,
}

/// How the hard limit restarts a session: this program with `[--project p] session restart ...`,
/// run in `cwd` (the daemon's own binary, in tests a stub).
struct Restarter {
    program: PathBuf,
    cwd: PathBuf,
}

pub struct Sessions {
    home: PathBuf,
    registry: PathBuf,
    config: SessionsConfig,
    emitter: Emitter,
    store: Store,
    restarter: Option<std::sync::Arc<Restarter>>,
    entries: Mutex<Vec<Entry>>,
    /// Pids of sessions whose missing waiter was reported, until it returns or they end.
    waiter_noted: Mutex<std::collections::HashSet<i32>>,
}

/// A step a session just reached.
struct Reached {
    identity: String,
    project: Option<String>,
    session: String,
    tokens: u64,
    threshold: u64,
    step: usize,
    kept: bool,
}

impl Sessions {
    pub fn new(
        home: PathBuf,
        registry: PathBuf,
        config: SessionsConfig,
        emitter: Emitter,
        store: Store,
    ) -> Self {
        // A missing or unreadable file is an empty registry.
        let entries = std::fs::read(&registry)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Sessions {
            home,
            registry,
            config,
            emitter,
            store,
            restarter: None,
            entries: Mutex::new(entries),
            waiter_noted: Default::default(),
        }
    }

    /// Writes the registry (atomically); best effort, a failed write only costs a restart's memory.
    fn persist(&self, entries: &[Entry]) {
        let path = &self.registry;
        let tmp = path.with_extension("json.tmp");
        let write = serde_json::to_vec(entries)
            .map_err(std::io::Error::other)
            .and_then(|b| std::fs::write(&tmp, b))
            .and_then(|()| std::fs::rename(&tmp, path));
        if let Err(e) = write {
            tracing::warn!("saving the session registry: {e}");
        }
    }

    /// Lets the hard limit restart sessions with `program` (run in `cwd`).
    pub fn with_restart(mut self, program: PathBuf, cwd: PathBuf) -> Self {
        self.restarter = Some(std::sync::Arc::new(Restarter { program, cwd }));
        self
    }

    pub(crate) fn steps(&self, identity: &str) -> SessionSteps {
        self.config.steps_for(identity)
    }

    /// Registers the session, or fills in what the later call knows for the same pid.
    pub fn register(&self, req: SessionRegister, now: DateTime<Utc>) -> SessionInfo {
        let mut entries = self.entries.lock().expect("sessions lock");
        // A different start time is a reused pid: the old entry is stale.
        entries.retain(|e| e.info.pid != req.pid || e.pid_start == req.pid_start);
        if let Some(e) = entries.iter_mut().find(|e| e.info.pid == req.pid) {
            e.info.pane = req.pane.or(e.info.pane.take());
            e.info.project = req.project.or(e.info.project.take());
            e.info.machine = req.machine.or(e.info.machine.take());
            if req.claude_session_id.is_some() && req.claude_session_id != e.info.claude_session_id
            {
                e.info.claude_session_id = req.claude_session_id;
                e.info.tokens = None;
                e.fired = [false; 4];
                e.kept = false;
            }
            let info = e.info.clone();
            self.persist(&entries);
            return info;
        }
        let info = SessionInfo {
            identity: req.identity,
            pid: req.pid,
            pane: req.pane,
            claude_session_id: req.claude_session_id,
            started_at: now,
            tokens: None,
            project: req.project,
            machine: req.machine,
            last_activity: None,
        };
        entries.push(Entry {
            info: info.clone(),
            pid_start: req.pid_start,
            fired: [false; 4],
            kept: false,
        });
        self.persist(&entries);
        info
    }

    pub async fn end(&self, req: SessionEnd) {
        let gone = {
            let mut entries = self.entries.lock().expect("sessions lock");
            let at = entries.iter().position(|e| e.info.pid == req.pid);
            let gone = at.map(|i| entries.remove(i));
            if gone.is_some() {
                self.persist(&entries);
            }
            gone
        };
        if let Some(e) = gone {
            self.emit_ended(&e).await;
        }
    }

    /// Gives a named advisor's session the mail that was parked in the shared inbox for it
    /// (marked "originally for advisor/<name>"), before this session ran: by the old move on
    /// session end, or a send while it wasn't running. A no-op when there is none (hwek).
    pub async fn recover_stranded(&self, identity: &str) {
        let Some(name) = identity.strip_prefix("advisor/") else {
            return;
        };
        let to = format!("{ADVISOR}/{name}");
        let mark = originally_for(name, "");
        match self
            .store
            .move_marked_unread_messages(ADVISOR, &to, &mark)
            .await
        {
            Ok(0) => {}
            Ok(n) => tracing::info!("moved {n} stranded messages to {to}"),
            Err(err) => tracing::warn!("recovering {to}'s stranded messages: {err}"),
        }
    }

    /// Whether a session named `advisor/<name>` is registered.
    pub fn is_running(&self, name: &str) -> bool {
        let identity = format!("advisor/{name}");
        let entries = self.entries.lock().expect("sessions lock");
        entries.iter().any(|e| e.info.identity == identity)
    }

    /// Whether a registered aide or advisor session has this identity (`aide`, `advisor`).
    pub fn has_identity(&self, identity: &str) -> bool {
        let entries = self.entries.lock().expect("sessions lock");
        entries.iter().any(|e| e.info.identity == identity)
    }

    /// Each session with its process start time, so a reader can tell a reused pid.
    pub(crate) fn with_starts(&self) -> Vec<(SessionInfo, String)> {
        let entries = self.entries.lock().expect("sessions lock");
        entries
            .iter()
            .map(|e| (e.info.clone(), e.pid_start.clone()))
            .collect()
    }

    /// Whether a handover is planned for the session at `pid`: `None` below the handover step.
    pub(crate) fn handover(&self, pid: i32) -> Option<String> {
        let entries = self.entries.lock().expect("sessions lock");
        let e = entries.iter().find(|e| e.info.pid == pid)?;
        if !e.fired[1] {
            None
        } else if e.kept {
            Some("not now: the human said to carry on".into())
        } else {
            Some("planned".into())
        }
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        let entries = self.entries.lock().expect("sessions lock");
        entries.iter().map(|e| e.info.clone()).collect()
    }

    /// The waiter-grace check for registered aide and advisor sessions (br-t8wk), as the
    /// orchestrator has: a session is live while it is in the registry (its pid is checked every
    /// tick, so a closed or dead one has left it), and then it should have a `bridle agent wake`
    /// open. With none for `grace` (from its start or the last wait's close) one incident and one
    /// note to the orchestrator are raised; a returning wait clears it. A `--stop` is on purpose
    /// and raises nothing.
    pub(crate) async fn check_waiters(
        &self,
        waiters: &crate::wake::Waiters,
        grace: std::time::Duration,
        now: DateTime<Utc>,
        incidents: &impl crate::orchestrator::Incidents,
    ) {
        let mut raise = Vec::new();
        {
            let mut noted = self.waiter_noted.lock().expect("sessions lock");
            let entries = self.entries.lock().expect("sessions lock");
            noted.retain(|p| entries.iter().any(|e| e.info.pid == *p));
            for e in entries.iter() {
                let i = &e.info;
                if !matches!(i.identity.as_str(), "aide" | "advisor")
                    && !i.identity.starts_with("advisor/")
                {
                    continue;
                }
                let target = format!("external:{}", i.identity);
                match waiters.principal_absent_since(&target, now, grace, i.started_at) {
                    None => {
                        noted.remove(&i.pid);
                    }
                    Some(since) if noted.insert(i.pid) => raise.push(format!(
                        "The {} session (pid {}) has no wake command running (`bridle agent wake`) since {}.",
                        i.identity,
                        i.pid,
                        since.format("%H:%M:%S UTC")
                    )),
                    Some(_) => {}
                }
            }
        }
        for text in raise {
            incidents.record(&text).await;
            incidents.ask_orchestrator(&text).await;
        }
    }

    /// Ends sessions whose pid is gone, reads the others' context files and announces
    /// thresholds crossed.
    pub async fn tick(&self) {
        let snapshot: Vec<(i32, String)> = {
            let entries = self.entries.lock().expect("sessions lock");
            entries
                .iter()
                .map(|e| (e.info.pid, e.pid_start.clone()))
                .collect()
        };
        // One process-table read for all sessions, none with no sessions.
        let pids: Vec<i32> = snapshot.iter().map(|(p, _)| *p).collect();
        let alive =
            tokio::task::spawn_blocking(move || crate::containment::are_same_processes(&snapshot))
                .await
                .unwrap_or_else(|_| vec![true; pids.len()]);
        for (pid, alive) in pids.into_iter().zip(alive) {
            if !alive {
                self.end(SessionEnd { pid }).await;
            }
        }
        let mut reached = Vec::new();
        {
            let mut entries = self.entries.lock().expect("sessions lock");
            for e in entries.iter_mut() {
                let Some(id) = e.info.claude_session_id.as_deref() else {
                    continue;
                };
                // Ids come from a hook's JSON: refuse anything that could leave the directory.
                if id.is_empty()
                    || !id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    continue;
                }
                let file = self.home.join("context").join(id);
                let Some(tokens) = std::fs::read_to_string(&file)
                    .ok()
                    .and_then(|t| t.trim().parse::<u64>().ok())
                else {
                    continue;
                };
                e.info.last_activity = std::fs::metadata(&file)
                    .and_then(|m| m.modified())
                    .ok()
                    .map(DateTime::<Utc>::from);
                if e.info.tokens.is_some_and(|last| tokens < last) {
                    e.fired = [false; 4]; // /compact
                    e.kept = false;
                }
                e.info.tokens = Some(tokens);
                let steps = self.steps(&e.info.identity);
                let Some(step) = (0..4).rev().find(|&i| tokens >= steps[i]) else {
                    continue;
                };
                if e.fired[step] {
                    continue;
                }
                for f in &mut e.fired[..=step] {
                    *f = true;
                }
                reached.push(Reached {
                    identity: e.info.identity.clone(),
                    project: e.info.project.clone(),
                    session: id.to_string(),
                    tokens,
                    threshold: steps[step],
                    step,
                    kept: std::mem::replace(&mut e.kept, false),
                });
            }
            self.persist(&entries);
        }
        for r in reached {
            let _ = self
                .emitter
                .emit(
                    event_kind::SESSION_CONTEXT,
                    "system".to_string(),
                    None,
                    json!({
                        "identity": r.identity,
                        "session": r.session,
                        "tokens": r.tokens,
                        "threshold": r.threshold,
                        "step": r.step,
                    }),
                )
                .await;
            self.warn(&r).await;
        }
    }

    /// The human's override: carry on past the step the session is at. Recorded as an event and
    /// told to the session; the next step asks again. There is none at the hard limit.
    pub async fn keep(&self, identity: &str) -> Result<(), String> {
        let (tokens, step) = {
            let mut entries = self.entries.lock().expect("sessions lock");
            let e = entries
                .iter_mut()
                .find(|e| e.info.identity == identity)
                .ok_or_else(|| format!("no running session {identity:?} (see `bridle status`)"))?;
            if e.fired[3] {
                return Err(
                    "at the hard limit the handover is forced; there is no override".into(),
                );
            }
            let step = e.fired.iter().rposition(|f| *f).ok_or_else(|| {
                format!("{identity} hasn't reached a warning step yet; nothing to override")
            })?;
            e.kept = true;
            let out = (e.info.tokens.unwrap_or_default(), step);
            self.persist(&entries);
            out
        };
        let _ = self
            .emitter
            .emit(
                event_kind::SESSION_OVERRIDE,
                "system".to_string(),
                None,
                json!({ "identity": identity, "tokens": tokens, "step": step }),
            )
            .await;
        let hard = self.steps(identity)[3] / 1000;
        self.tell(
            &format!("external:{identity}"),
            format!(
                "The human says to carry on: no handover now. You'll be asked again at the next \
                 step; at {hard}k the handover is forced."
            ),
        )
        .await;
        Ok(())
    }

    /// The message to the session and to the human for a step reached; the hard limit then
    /// restarts the session.
    async fn warn(&self, r: &Reached) {
        let k = r.tokens / 1000;
        let steps = self.steps(&r.identity);
        let (next, hard) = (steps.get(r.step + 1).map(|t| t / 1000), steps[3] / 1000);
        let id = &r.identity;
        let write = "`bridle handover write --file -`";
        let kept = if r.kept {
            " (You carried on at the last step; asking again.)"
        } else {
            ""
        };
        let (session, human) = match r.step {
            0 => (
                format!(
                    "Your context is {k}k tokens. Nothing to do yet; the human has been told (once, by the aide), and \
                     you'll be told again at {}k.",
                    next.unwrap_or(hard)
                ),
                format!(
                    "{id} is at {k}k tokens of context. `bridle session restart {id} --fresh` \
                     restarts it clean; `--handover` asks for a note first."
                ),
            ),
            1 => (
                format!(
                    "Your context is {k}k tokens. You have the authority to restart yourself: run \
                     `bridle session restart {id}`. The human is told through the aide; don't \
                     announce it again. It asks you for a handover note (what you were doing, open threads, \
                     what the next session needs): write it with {write} and the restart follows. \
                     If the human is mid-conversation and says keep going, carry on; they can \
                     override with `bridle session keep`.{kept}"
                ),
                format!(
                    "{id} is at {k}k tokens and will hand over and restart itself. Carry on \
                     instead with `bridle session keep {id}`; restart fresh with `bridle session \
                     restart {id} --fresh` (no handover).{kept}"
                ),
            ),
            2 => (
                format!(
                    "Your context is {k}k tokens: the normal ceiling, and you should have \
                     restarted already. Run `bridle session restart {id}` (the human is told through \
                     the aide; don't announce it again) and write the handover note it asks for ({write}), unless the \
                     human says otherwise. At {hard}k the restart is forced.{kept}"
                ),
                format!(
                    "{id} is at {k}k tokens, the normal ceiling: it will hand over and restart \
                     itself. Override with `bridle session keep {id}` (forced at {hard}k), or \
                     restart fresh with `bridle session restart {id} --fresh`.{kept}"
                ),
            ),
            _ => (
                format!(
                    "Your context is {k}k tokens: the hard limit. Write your handover note with \
                     {write} now; the session is restarted when it is recorded, and in any case \
                     within minutes. No override."
                ),
                format!("{id} is at {k}k tokens, the hard limit: it is being restarted."),
            ),
        };
        // One notice per channel: the session acts on its own, and the aide (the human's channel)
        // relays this once. The session is told not to announce it again.
        if id == "aide" {
            self.tell(AIDE, format!("{session} {human}")).await;
        } else {
            self.tell(&format!("external:{id}"), session).await;
            self.tell(AIDE, format!("{human} (Relay once.)")).await;
        }
        if r.step == 3 {
            self.force_restart(r);
        }
    }

    /// The hard limit: `bridle session restart <id>` (a handover first); if the note never comes,
    /// again with `--fresh`. The outcome goes to the human.
    fn force_restart(&self, r: &Reached) {
        let Some(rs) = self.restarter.clone() else {
            return;
        };
        let (store, emitter) = (self.store.clone(), self.emitter.clone());
        let (identity, project) = (r.identity.clone(), r.project.clone());
        tokio::spawn(async move {
            let (_, out) = run_restart(&rs, project.as_deref(), &identity, None).await;
            let body = format!("Hard-limit restart of {identity}: {out}");
            insert_note(&store, &emitter, AIDE, body).await;
        });
    }

    /// A `[[restart]]` entry fired: the same handover-then-restart as the hard limit, with the
    /// reason in the request. `None` when the session is not running or there is no binary to
    /// restart with; else whether a handover note came, and the command's output.
    pub async fn scheduled_restart(&self, identity: &str, reason: &str) -> Option<(bool, String)> {
        let rs = self.restarter.clone()?;
        let project = self
            .list()
            .into_iter()
            .find(|s| s.identity == identity)?
            .project;
        Some(run_restart(&rs, project.as_deref(), identity, Some(reason)).await)
    }

    pub fn has_restarter(&self) -> bool {
        self.restarter.is_some()
    }

    async fn tell(&self, to: &str, body: String) {
        insert_note(&self.store, &self.emitter, to, body).await;
    }

    async fn emit_ended(&self, e: &Entry) {
        let _ = self
            .emitter
            .emit(
                event_kind::SESSION_ENDED,
                "system".to_string(),
                None,
                json!({ "identity": e.info.identity, "pid": e.info.pid }),
            )
            .await;
    }
}

/// `bridle session restart <identity>` (a handover first, with `reason` in the request); if the
/// note never comes, again with `--fresh`. Whether the note came, and the last output.
async fn run_restart(
    rs: &Restarter,
    project: Option<&str>,
    identity: &str,
    reason: Option<&str>,
) -> (bool, String) {
    let mut out = String::new();
    for fresh in [false, true] {
        let mut cmd = tokio::process::Command::new(&rs.program);
        if let Some(p) = project {
            cmd.args(["--project", p]);
        }
        cmd.args(["session", "restart", identity])
            .current_dir(&rs.cwd)
            .env_remove("BRIDLE_AGENT_ID")
            .env_remove("BRIDLE_AS");
        if fresh {
            cmd.arg("--fresh");
        } else if let Some(r) = reason {
            cmd.args(["--reason", r]);
        }
        match cmd.output().await {
            Ok(o) if o.status.success() => {
                return (
                    !fresh,
                    String::from_utf8_lossy(&o.stdout).trim().to_string(),
                );
            }
            Ok(o) => out = String::from_utf8_lossy(&o.stderr).trim().to_string(),
            Err(e) => out = e.to_string(),
        }
    }
    (false, out)
}

/// The identity `bridle status` lists for what a user types: a role (`advisor`, `aide`), or
/// `advisor/<name>` (a bare name is an advisor's).
pub fn session_identity(identifier: &str) -> String {
    if identifier.contains('/') || matches!(identifier, "advisor" | "aide") {
        identifier.to_string()
    } else {
        format!("advisor/{identifier}")
    }
}

/// A note from the system to an external principal, delivered at once.
pub(crate) async fn insert_note(store: &Store, emitter: &Emitter, to: &str, body: String) {
    let m = store
        .insert_message(NewMessage {
            from: "system".into(),
            to: to.into(),
            to_kind: RecipientKind::External,
            kind: MessageKind::Note,
            body,
            reply_to: None,
            when: When::Now,
            state: MessageState::Written,
        })
        .await;
    match m {
        Ok(m) => {
            let _ = emitter
                .emit(
                    event_kind::MESSAGE_SENT,
                    "system".to_string(),
                    None,
                    json!({ "message": m.id, "to": to }),
                )
                .await;
        }
        Err(e) => tracing::warn!("session warning to {to}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    async fn fixture() -> (Sessions, tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = Store::open(dir.path().join("bridle.db"))
            .await
            .expect("store");
        let s = Sessions::new(
            dir.path().to_path_buf(),
            dir.path().join("sessions.json"),
            SessionsConfig {
                warn: [100, 200, 300, 400],
                ..Default::default()
            },
            Emitter::new(store.clone()),
            store.clone(),
        );
        (s, dir, store)
    }

    fn reg(pid: i32, start: &str, sid: Option<&str>) -> SessionRegister {
        SessionRegister {
            identity: "advisor/alice".into(),
            pid,
            pid_start: start.into(),
            pane: Some("%3".into()),
            claude_session_id: sid.map(Into::into),
            project: Some("bridle".into()),
            machine: Some("nuc".into()),
        }
    }

    fn write_context(dir: &tempfile::TempDir, id: &str, tokens: u64) {
        let d = dir.path().join("context");
        std::fs::create_dir_all(&d).expect("mkdir");
        std::fs::write(d.join(id), format!("{tokens}\n")).expect("write");
    }

    #[tokio::test]
    async fn register_update_and_end_round_trip() {
        let (s, _dir, _store) = fixture().await;
        s.register(reg(42, "t0", None), Utc::now());
        let info = s.register(reg(42, "t0", Some("sess-1")), Utc::now());
        assert_eq!(info.claude_session_id.as_deref(), Some("sess-1"));
        assert_eq!(info.pane.as_deref(), Some("%3"));
        assert_eq!(s.list().len(), 1);
        s.end(SessionEnd { pid: 42 }).await;
        assert!(s.list().is_empty());
    }

    #[tokio::test]
    async fn the_registry_survives_a_restart_and_drops_the_dead_and_the_reused() {
        let (s, dir, store) = fixture().await;
        let me = i32::try_from(std::process::id()).expect("pid");
        let start = real_start();
        s.register(reg(me, &start, Some("sess-1")), Utc::now());
        // A pid that is gone, and one that is alive with a different start time.
        s.register(reg(i32::MAX - 1, "never", None), Utc::now());
        let mut reused = reg(1, "not-init's-start", None);
        reused.identity = "advisor/bob".into();
        s.register(reused, Utc::now());
        drop(s);

        let s = Sessions::new(
            dir.path().to_path_buf(),
            dir.path().join("sessions.json"),
            SessionsConfig::default(),
            Emitter::new(store.clone()),
            store.clone(),
        );
        assert_eq!(s.list().len(), 3, "reloaded");
        s.tick().await;
        let left = s.list();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].pid, me);
        assert_eq!(left[0].claude_session_id.as_deref(), Some("sess-1"));
        // The drop is persisted too.
        let s2 = Sessions::new(
            dir.path().to_path_buf(),
            dir.path().join("sessions.json"),
            SessionsConfig::default(),
            Emitter::new(store.clone()),
            store,
        );
        assert_eq!(s2.list().len(), 1);
    }

    #[tokio::test]
    async fn registries_with_their_own_files_do_not_see_each_other() {
        let (a, dir, store) = fixture().await;
        a.register(reg(42, "t0", None), Utc::now());
        let b = Sessions::new(
            dir.path().to_path_buf(),
            dir.path().join("other-sessions.json"),
            SessionsConfig::default(),
            Emitter::new(store.clone()),
            store,
        );
        assert!(b.list().is_empty());
        b.register(reg(43, "t1", None), Utc::now());
        assert_eq!(a.list().len(), 1);
    }

    async fn events(store: &Store, kind: &str) -> usize {
        let q = bridle_api::types::EventQuery {
            kind: Some(kind.into()),
            ..Default::default()
        };
        store.list_events(q).await.expect("events").len()
    }

    async fn notes_to(store: &Store, to: &str) -> Vec<String> {
        let q = crate::store::ListMessages {
            to: Some(to.into()),
            ..Default::default()
        };
        let m = store.list_messages(q).await.expect("messages");
        m.into_iter().map(|m| m.body).collect()
    }

    fn register_self(s: &Sessions) {
        s.register(
            reg(std::process::id() as i32, &real_start(), Some("sess-1")),
            Utc::now(),
        );
    }

    #[tokio::test]
    async fn the_200k_step_tells_the_session_to_hand_over_and_restart_itself() {
        let (s, dir, store) = fixture().await;
        register_self(&s);
        write_context(&dir, "sess-1", 200);
        s.tick().await;
        let to_session = notes_to(&store, "external:advisor/alice").await;
        assert_eq!(to_session.len(), 1, "{to_session:?}");
        let note = &to_session[0];
        assert!(note.contains("restart yourself"), "{note}");
        assert!(
            note.contains("bridle session restart advisor/alice"),
            "{note}"
        );
        assert!(note.contains("bridle handover write --file -"), "{note}");
        assert!(!note.contains("Plan a handover"), "{note}");
    }

    #[tokio::test]
    async fn each_step_fires_once_warns_both_and_resets_on_a_lower_reading() {
        let (s, dir, store) = fixture().await;
        register_self(&s);
        let count = || events(&store, event_kind::SESSION_CONTEXT);
        write_context(&dir, "sess-1", 50);
        s.tick().await;
        assert_eq!(count().await, 0);
        // A jump over two steps announces only the highest.
        write_context(&dir, "sess-1", 300);
        s.tick().await;
        s.tick().await;
        assert_eq!(count().await, 1);
        assert_eq!(s.list()[0].tokens, Some(300));
        assert!(s.list()[0].last_activity.is_some());
        let to_session = notes_to(&store, "external:advisor/alice").await;
        let to_human = notes_to(&store, AIDE).await;
        assert_eq!((to_session.len(), to_human.len()), (1, 1));
        assert!(to_session[0].contains("normal ceiling"), "{to_session:?}");
        assert!(
            to_session[0].contains("bridle handover write --file -")
                && !to_session[0].contains(".md"),
            "{to_session:?}"
        );
        assert!(to_human[0].contains("bridle session keep advisor/alice"));
        // One notice per channel: the session is not told to announce it to the human too.
        assert!(
            to_session[0].contains("don't announce") && !to_session[0].contains("I'm at"),
            "{to_session:?}"
        );
        assert!(to_human[0].ends_with("(Relay once.)"), "{to_human:?}");
        // The next step asks again; /compact resets.
        write_context(&dir, "sess-1", 10);
        s.tick().await;
        write_context(&dir, "sess-1", 100);
        s.tick().await;
        assert_eq!(count().await, 2);
        assert!(notes_to(&store, AIDE).await[1].contains("restart"));
    }

    #[tokio::test]
    async fn an_override_is_recorded_and_the_next_step_asks_again() {
        let (s, dir, store) = fixture().await;
        register_self(&s);
        assert!(
            s.keep("advisor/alice").await.is_err(),
            "no step reached yet"
        );
        assert!(s.keep("advisor/bob").await.is_err(), "no such session");
        write_context(&dir, "sess-1", 200);
        s.tick().await;
        s.keep("advisor/alice").await.expect("keep");
        assert_eq!(events(&store, event_kind::SESSION_OVERRIDE).await, 1);
        let to_session = notes_to(&store, "external:advisor/alice").await;
        assert!(to_session[1].contains("carry on"), "{to_session:?}");
        write_context(&dir, "sess-1", 300);
        s.tick().await;
        let to_session = notes_to(&store, "external:advisor/alice").await;
        assert!(to_session[2].contains("You carried on"), "{to_session:?}");
    }

    #[tokio::test]
    async fn the_hard_limit_has_no_override_and_forces_a_restart() {
        let (s, dir, store) = fixture().await;
        // A stub `bridle`: records its arguments; the handover attempt fails, so --fresh follows.
        let log = dir.path().join("calls");
        let stub = dir.path().join("stub.sh");
        std::fs::write(
            &stub,
            format!(
                "#!/bin/sh\necho \"$@\" >> {}\ncase \"$*\" in *--fresh*) echo restarted;; \
                 *) echo no note >&2; exit 1;; esac\n",
                log.display()
            ),
        )
        .expect("stub");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let s = s.with_restart(stub, dir.path().to_path_buf());
        register_self(&s);
        write_context(&dir, "sess-1", 400);
        s.tick().await;
        assert!(s.keep("advisor/alice").await.is_err());
        let to_session = notes_to(&store, "external:advisor/alice").await;
        assert!(to_session[0].contains("hard limit"), "{to_session:?}");
        for _ in 0..300 {
            if notes_to(&store, AIDE).await.len() == 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let calls = std::fs::read_to_string(&log).expect("calls");
        assert_eq!(
            calls.lines().collect::<Vec<_>>(),
            [
                "--project bridle session restart advisor/alice",
                "--project bridle session restart advisor/alice --fresh"
            ]
        );
        assert!(
            notes_to(&store, AIDE).await[1].contains("restarted"),
            "{:?}",
            notes_to(&store, AIDE).await
        );
    }

    #[tokio::test]
    async fn a_session_whose_pid_is_gone_is_ended() {
        let (s, _dir, _store) = fixture().await;
        s.register(
            reg(std::process::id() as i32, "not its start time", None),
            Utc::now(),
        );
        s.tick().await;
        assert!(s.list().is_empty());
    }

    // nextest runs each test in its own process, so the snapshot counter is this test's alone.
    #[tokio::test]
    async fn a_tick_reads_the_process_table_once_for_all_sessions_and_not_at_all_for_none() {
        use std::sync::atomic::Ordering;
        let (s, _dir, _store) = fixture().await;
        s.tick().await;
        assert_eq!(crate::containment::SNAPSHOTS.load(Ordering::Relaxed), 0);
        let me = std::process::id() as i32;
        let start = real_start();
        let taken = crate::containment::SNAPSHOTS.load(Ordering::Relaxed);
        for _ in 0..3 {
            s.register(reg(me, &start, None), Utc::now());
        }
        s.tick().await;
        assert_eq!(
            crate::containment::SNAPSHOTS.load(Ordering::Relaxed),
            taken + 1
        );
    }

    fn real_start() -> String {
        crate::containment::start_time(std::process::id() as i32).expect("own start time")
    }

    #[derive(Default)]
    struct Said(Mutex<Vec<String>>, Mutex<Vec<String>>);
    impl crate::orchestrator::Incidents for Said {
        async fn record(&self, text: &str) {
            self.0.lock().unwrap().push(text.into());
        }
        async fn ask_orchestrator(&self, text: &str) {
            self.1.lock().unwrap().push(text.into());
        }
    }

    #[tokio::test]
    async fn a_live_aide_with_no_waiter_raises_once_and_clears_when_it_returns() {
        let (s, _dir, _store) = fixture().await;
        let t0 = Utc::now();
        let grace = std::time::Duration::from_secs(60);
        let at = |secs: i64| t0 + chrono::Duration::seconds(secs);
        let waiters = crate::wake::Waiters::new(t0);
        let said = Said::default();
        let mut aide = reg(42, "t0", None);
        aide.identity = "aide".into();
        s.register(aide, t0);
        // Inside the grace, and no session at all (advisor/alice isn't registered): nothing.
        s.check_waiters(&waiters, grace, at(30), &said).await;
        assert!(said.0.lock().unwrap().is_empty());
        // Past it: one incident and one note, however many ticks follow.
        for secs in [90, 120, 150] {
            s.check_waiters(&waiters, grace, at(secs), &said).await;
        }
        assert_eq!(said.0.lock().unwrap().len(), 1);
        assert_eq!(said.1.lock().unwrap().len(), 1);
        // A waiter returns: cleared, so a later absence is reported again.
        let (g, _rx) = waiters.principal_opened("external:aide", None);
        s.check_waiters(&waiters, grace, at(160), &said).await;
        drop(g);
        s.check_waiters(
            &waiters,
            grace,
            Utc::now() + chrono::Duration::seconds(300),
            &said,
        )
        .await;
        assert_eq!(said.0.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_stopped_waiter_or_a_closed_session_raises_nothing() {
        let (s, _dir, _store) = fixture().await;
        let t0 = Utc::now();
        let grace = std::time::Duration::from_secs(60);
        let later = t0 + chrono::Duration::seconds(300);
        let waiters = crate::wake::Waiters::new(t0);
        let said = Said::default();
        s.register(reg(42, "t0", None), t0);
        waiters.end_principal_waits("external:advisor/alice", None);
        s.check_waiters(&waiters, grace, later, &said).await;
        assert!(said.0.lock().unwrap().is_empty());
        // The same session without the stop would have raised; once closed it doesn't.
        let fresh = crate::wake::Waiters::new(t0);
        s.end(SessionEnd { pid: 42 }).await;
        s.check_waiters(&fresh, grace, later, &said).await;
        assert!(said.0.lock().unwrap().is_empty());
    }
}
