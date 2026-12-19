//! The bridle daemon: store, supervisor, containment and the HTTP API.
//! See docs/design/agent-host/.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use bridle_api::discovery;
use bridle_api::probe::{PROBE_WAITS, Verdict};
use bridle_api::types::{
    AgentState, DaemonInfo, ExitInfo, PrincipalKind, SpawnRequest, event_kind,
};
use chrono::Utc;
use serde_json::json;
use tokio::sync::watch;

pub mod autopush;
pub mod ci;
pub mod config;
pub mod containment;
pub mod cost_audit;
mod daemon_watch;
mod diagnose;
pub mod disk;
pub mod divergence;
pub mod doc_watch;
mod events;
pub mod focus;
pub mod governor;
pub mod handover;
pub mod impact;
mod integrator;
pub mod load;
pub mod mentions;
mod open_watch;
mod orchestrator;
mod outbox;
pub mod paths;
pub mod ports;
mod principal_wake;
mod queue_nudge;
pub mod reevaluate;
pub mod release;
mod restart;
mod restart_at;
pub mod rollback;
pub mod rules;
mod schedule;
mod server;
pub mod sessions;
pub mod signing;
mod stage_land;
mod stage_watch;
pub mod stages;
pub mod state_branch;
pub mod store;
mod supervisor;
pub mod sync;
mod tasks;
pub mod ticket_file;
mod ticket_links;
mod token_watch;
mod upgrade;
pub mod usage_groups;
pub mod usage_http;
pub mod usage_periods;
pub mod wake;
pub mod warm_build;
pub mod workflow_checkout;
pub mod worktree;

pub use governor::Governor;
pub use orchestrator::live_recorded_pid;
pub use release::{Asset as ReleaseAsset, Release, ReleaseSource};
pub use supervisor::{AgentManager, DAEMON_SHUTDOWN_REASON, SupervisorError, ToTarget};
pub use upgrade::UpgradeHooks;

use config::Config;
use events::Emitter;
use paths::{Workspace, write_secret_file};
use store::{Principal, Store};

/// How long the event log keeps rows (docs/design/agent-host/api.md, Events).
const EVENT_RETENTION_DAYS: i64 = 30;

/// Options for `bridle serve`.
#[derive(Debug, Clone)]
pub struct ServeOptions {
    /// The clone's main checkout.
    pub repo: PathBuf,
    /// Defaults to the repo's parent directory.
    pub workspace: Option<PathBuf>,
    /// Defaults to the repo directory's name.
    pub project: Option<String>,
    /// Defaults to config `[daemon] listen`, else `127.0.0.1:0`.
    pub listen: Option<SocketAddr>,
}

/// Test/embedding hooks that aren't part of the CLI-facing `ServeOptions`
/// (adding fields there would break `bridle`'s struct literal).
#[derive(Debug, Clone)]
pub struct Overrides {
    /// The `claude` executable to spawn. Defaults to `$BRIDLE_CLAUDE_BIN`,
    /// else `"claude"`.
    pub claude_program: String,
    /// Whether to also write the machine-wide registry entry. Tests set
    /// this to `false` and rely on `bridle_home` isolation instead.
    pub write_registry: bool,
    /// Overrides the machine-wide `~/.bridle` (or `$BRIDLE_HOME`) directory
    /// that [`config::Config::load`] reads `[budget]` from. `None` (the
    /// real `serve` default) uses the real machine home; tests set this to
    /// a per-test tempdir so they never read the real machine's
    /// `~/.bridle/config.toml`.
    pub bridle_home: Option<PathBuf>,
    /// Also drives the context governor's per-agent check (htp6b): both
    /// are cheap per-agent scans with no need for separate cadences.
    pub stall_check_interval: Duration,
    pub tracker_interval: Duration,
    /// How often the governor tick fires; each tick separately decides
    /// whether a `get_usage` poll is actually due, per the next two fields.
    pub governor_interval: Duration,
    /// usage-and-budget.md, Seeing the windows: how long to wait between
    /// polls below `hold_at`.
    pub governor_poll_interval_normal: Duration,
    /// ...and at or above it.
    pub governor_poll_interval_above_hold: Duration,
    /// The governor's HTTP usage source. Tests point it at a local server
    /// (or a dead port) so they never reach the real endpoint or token.
    pub usage_http: usage_http::UsageHttp,
    /// How often pending state-branch writes are flushed to one commit
    /// (docs/design/storage.md, "The state branch"). There's no immediate-
    /// flush trigger yet (that arrives with `accept`), so this is the only
    /// thing that commits task records durably right now.
    pub task_flush_interval: Duration,
    /// How often [`tasks::TicketManager::tick_claim_lease_check`] walks open
    /// claims for a stale lease.
    pub claim_lease_check_interval: Duration,
    /// How often [`ports::tick`] frees ports whose pid or owner agent is gone.
    pub port_check_interval: Duration,
    /// Whether the machine load watch runs (`[machine] check_interval` still applies), and the
    /// origin divergence watch with it. Tests turn it off so a loaded host does not hold their
    /// spawns and no test daemon runs `git fetch`.
    pub load_watch: bool,
    /// Canned CI status and build command for `restart --upgrade` (tests).
    pub upgrade: UpgradeHooks,
    /// The CI watcher's tick, which also carries the self-upgrade check.
    pub ci_tick_interval: Duration,
    /// How long a restart drains before it wakes the orchestrator (once).
    pub drain_wake_after: Duration,
    /// How often a task finishing its settle period is looked for.
    pub settle_wake_interval: Duration,
    /// How often the document-review watcher looks at the documents under review.
    pub doc_watch_interval: Duration,
    /// How long the queue stays unchanged before the manager is nudged.
    pub queue_nudge_debounce: Duration,
    /// How long readied tasks must stop arriving before the PM is told they're open.
    /// How long a message sent with no waiter may sit unread before its sender is told.
    pub unread_note_after: Duration,
    pub open_watch_debounce: Duration,
    /// This machine's name for `owner.toml`. `None` asks `[machine] name`, then `hostname`.
    pub host: Option<String>,
}

impl Default for Overrides {
    fn default() -> Self {
        Self {
            claude_program: std::env::var("BRIDLE_CLAUDE_BIN")
                .unwrap_or_else(|_| "claude".to_string()),
            write_registry: true,
            bridle_home: None,
            stall_check_interval: Duration::from_secs(30),
            tracker_interval: Duration::from_secs(2),
            governor_interval: Duration::from_secs(30),
            governor_poll_interval_normal: Duration::from_secs(5 * 60),
            governor_poll_interval_above_hold: Duration::from_secs(30),
            usage_http: Default::default(),
            task_flush_interval: Duration::from_secs(30),
            claim_lease_check_interval: Duration::from_secs(30),
            port_check_interval: Duration::from_secs(30),
            load_watch: true,
            upgrade: UpgradeHooks::default(),
            ci_tick_interval: ci::TICK_INTERVAL,
            drain_wake_after: Duration::from_secs(3600),
            settle_wake_interval: Duration::from_secs(30),
            doc_watch_interval: Duration::from_secs(30),
            queue_nudge_debounce: queue_nudge::DEBOUNCE,
            open_watch_debounce: open_watch::DEBOUNCE,
            unread_note_after: Duration::from_secs(3 * 60),
            host: None,
        }
    }
}

/// A running daemon, for tests and for `run()` itself to drive.
pub struct RunningDaemon {
    pub url: String,
    pub info: DaemonInfo,
    /// The agent manager, for tests that need to reach into it (a stuck spawn).
    pub manager: AgentManager,
    /// The lands in flight, for tests that shorten the drain's cap on them.
    pub lands: server::Lands,
    shutdown_tx: watch::Sender<bool>,
    restart_requested: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join_handle: tokio::task::JoinHandle<()>,
}

impl RunningDaemon {
    /// Triggers the same graceful shutdown sequence as SIGTERM or
    /// `POST /v1/shutdown`.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// True once `POST /v1/restart` has triggered the shutdown: [`run`] then execs.
    pub fn restart_requested(&self) -> bool {
        self.restart_requested
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Waits for the daemon to finish shutting down (which must have been
    /// triggered already, by [`RunningDaemon::shutdown`], a signal, or the
    /// API).
    pub async fn join(self) -> anyhow::Result<()> {
        self.join_handle
            .await
            .map_err(|e| anyhow::anyhow!("daemon task panicked: {e}"))
    }
}

/// Run the daemon until shutdown (SIGINT/SIGTERM or `POST /v1/shutdown`).
/// Writes `daemon.json` and the machine registry entry once listening.
pub async fn run(opts: ServeOptions) -> anyhow::Result<()> {
    // Before anything can replace the binary on disk.
    let _ = exe_path();
    let overrides = Overrides::default();
    let ws = Workspace::new(opts.repo.clone(), opts.workspace.clone());
    let pending = match rollback::begin(&ws) {
        Ok(p) => p,
        Err(reason) => return Err(roll_back(&ws, &reason)),
    };
    let mut running = match start(opts.clone(), overrides.clone()).await {
        Ok(r) => r,
        Err(e) if pending => return Err(roll_back(&ws, &format!("{e:#}"))),
        Err(e) => return Err(e),
    };
    loop {
        let restart = running.restart_requested.clone();
        running.join().await?;
        if !restart.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        // Same PID and terminal; only returns on failure.
        let err = exec_self();
        if rollback::is_pending(&ws) {
            // The agents are stopped and daemon.json is gone: put the previous binary back first.
            return Err(roll_back(
                &ws,
                &format!("exec of the new binary failed: {err}"),
            ));
        }
        // An unattended machine must not lose its daemon to a restart (fpde): serve again from
        // this process.
        running = start_after_failed_restart(opts.clone(), overrides.clone(), &err).await?;
    }
}

/// A restart's exec failed after the daemon had shut down. Starts it again in this process:
/// `start` listens anew, resumes the agents the restart recorded and delivers the messages held
/// meanwhile (they are in the store, and the drain flag is per process, so it is lifted). The
/// error is logged, recorded as a `restart.failed` event and woken to the orchestrator.
pub async fn start_after_failed_restart(
    opts: ServeOptions,
    overrides: Overrides,
    error: &str,
) -> anyhow::Result<RunningDaemon> {
    tracing::error!(%error, "restart failed; serving again from the running process");
    start_inner(opts, overrides, Some(error.to_string())).await
}

/// This binary's path, resolved once. On Linux `current_exe()` reads `/proc/self/exe`, which
/// says `<path> (deleted)` after `cargo install` replaces the file, so a later call would name a
/// path that doesn't exist (fpde).
pub fn exe_path() -> std::io::Result<PathBuf> {
    static EXE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(p) = EXE.get() {
        return Ok(p.clone());
    }
    let p = strip_deleted(std::env::current_exe()?);
    Ok(EXE.get_or_init(|| p).clone())
}

/// Drops the ` (deleted)` suffix Linux appends to the path of a replaced binary.
fn strip_deleted(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(s) => PathBuf::from(s),
        None => p,
    }
}

/// Replaces this process with the (possibly just replaced) binary at the same path; only
/// returns, with the reason, on failure.
fn exec_self() -> String {
    match exe_path() {
        Ok(exe) => exec_path(&exe),
        Err(e) => {
            let msg = format!("finding the running binary: {e}");
            tracing::error!(%msg, "restart exec failed");
            msg
        }
    }
}

fn exec_path(exe: &Path) -> String {
    use std::os::unix::process::CommandExt;
    let err = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .exec();
    let msg = format!("exec {} failed: {err}", exe.display());
    tracing::error!(%msg, "restart exec failed");
    msg
}

/// The upgraded binary can't start: put the previous one back and exec it. Only returns (the
/// error to report) when even that fails.
fn roll_back(ws: &Workspace, reason: &str) -> anyhow::Error {
    tracing::error!(%reason, "upgraded binary failed to start; rolling back");
    let exe = match exe_path() {
        Ok(e) => e,
        Err(e) => return anyhow::anyhow!("rollback: finding the running binary: {e}"),
    };
    let msg =
        format!("the upgraded binary failed to start ({reason}); rolled back to the previous one");
    if let Err(e) = rollback::restore(ws, &exe, &msg) {
        return anyhow::anyhow!("rollback after `{reason}` failed: {e:#}");
    }
    anyhow::anyhow!("rollback: {}", exec_self())
}

/// The port `[projects]` gives `project` when it lives on this machine.
fn this_machine_port(machines: &bridle_api::machines::MachineMap, project: &str) -> Option<u16> {
    let place = machines.projects.get(project)?;
    (machines.machine.name.as_deref() == Some(place.machine.as_str())).then_some(place.port)
}

/// Where the daemon listens. `--listen`, then `[daemon] listen`, then the port `[projects]`
/// gives this machine's project on loopback plus the Tailscale address (never `0.0.0.0`),
/// else `default` (k7mw).
fn bind_addrs(
    cli: Option<SocketAddr>,
    configured: Option<SocketAddr>,
    port: Option<u16>,
    default: SocketAddr,
    tailscale: Option<std::net::IpAddr>,
) -> Vec<SocketAddr> {
    if let Some(a) = cli.or(configured) {
        return vec![a];
    }
    let Some(port) = port else {
        return vec![default];
    };
    let mut addrs = vec![SocketAddr::from(([127, 0, 0, 1], port))];
    addrs.extend(tailscale.map(|ip| SocketAddr::new(ip, port)));
    addrs
}

/// This machine's Tailscale IPv4 address, if `tailscale` is installed and up.
async fn tailscale_ip() -> Option<std::net::IpAddr> {
    let out = tokio::process::Command::new("tailscale")
        .args(["ip", "-4"])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

/// How often, and for how long, a daemon that started without Tailscale looks for it again.
const TAILSCALE_RETRY_EVERY: Duration = Duration::from_secs(5);
const TAILSCALE_RETRY_FOR: Duration = Duration::from_secs(5 * 60);

/// Polls `lookup` until it gives an address, then binds it on `port`. `None` when `give_up`
/// passes (logged at warn), shutdown comes first, or the bind fails.
async fn bind_when_tailscale_up<F, Fut>(
    lookup: F,
    port: u16,
    every: Duration,
    give_up: Duration,
    mut shutdown: watch::Receiver<bool>,
) -> Option<tokio::net::TcpListener>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Option<std::net::IpAddr>>,
{
    let deadline = tokio::time::Instant::now() + give_up;
    loop {
        tokio::select! {
            _ = tokio::time::sleep(every) => {}
            _ = shutdown.wait_for(|v| *v) => return None,
        }
        if let Some(ip) = lookup().await {
            let addr = SocketAddr::new(ip, port);
            return match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => {
                    tracing::warn!(bound = %addr, "Tailscale came up: now also listening on it; every request from another machine needs a bearer token, reads included");
                    Some(l)
                }
                Err(e) => {
                    tracing::warn!(error = %e, %addr, "Tailscale came up but binding its address failed: loopback only");
                    None
                }
            };
        }
        if tokio::time::Instant::now() >= deadline {
            tracing::warn!(
                "no Tailscale address after {}s: giving up, loopback only until the daemon restarts",
                give_up.as_secs()
            );
            return None;
        }
    }
}

async fn serve_listener(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    mut rx: watch::Receiver<bool>,
) {
    let graceful = async move {
        let _ = rx.wait_for(|v| *v).await;
    };
    if let Err(e) = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(graceful)
    .await
    {
        tracing::error!(error = %e, "axum serve error");
    }
}

/// A release daemon with no explicit `workflow` makes sure its own tag's checkout is there
/// (chvf step 3) and reloads the config to pick it up. A failed fetch leaves the previous tag's
/// directory in use and returns the one report for the orchestrator.
async fn ensure_own_workflow(
    repo: &Path,
    overrides: &Overrides,
    config: &mut Config,
) -> Option<String> {
    let version = env!("CARGO_PKG_VERSION");
    let home = overrides
        .bridle_home
        .clone()
        .unwrap_or_else(discovery::bridle_home);
    if config.self_upgrade != config::SelfUpgrade::Release
        || !workflow_checkout::is_unpinned(&home, config.workflow.as_deref())
        || workflow_checkout::has(&home, version)
    {
        return None;
    }
    let slug = release::release_repo(config.release_repo.as_deref());
    let tag = workflow_checkout::tag_for(version);
    let h = home.clone();
    let fetched = tokio::task::spawn_blocking(move || {
        let url = workflow_checkout::url_for(&h, &slug);
        workflow_checkout::ensure(&h, &url, &tag)
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    match fetched {
        Ok(()) => {
            match Config::load_with_home(repo, Some(&home)) {
                Ok(c) => *config = c,
                Err(e) => tracing::warn!(error = %e, "reloading config after the workflow fetch"),
            }
            None
        }
        Err(e) => Some(format!(
            "no workflow checkout for v{version}, using the previous tag's: {e}"
        )),
    }
}

/// Starts the daemon and returns once it's listening, autostart has run,
/// and background tasks are up. Does not block for shutdown; see
/// [`RunningDaemon::join`].
/// The `meta` key holding a project drain's hold: `1` while held, `0` or absent when not.
pub(crate) const PROJECT_HELD_KEY: &str = "project.held";

pub async fn start(opts: ServeOptions, overrides: Overrides) -> anyhow::Result<RunningDaemon> {
    start_inner(opts, overrides, None).await
}

/// [`start`]; `restart_error` is why the restart before this start could not exec.
async fn start_inner(
    opts: ServeOptions,
    overrides: Overrides,
    restart_error: Option<String>,
) -> anyhow::Result<RunningDaemon> {
    // First, so a detached daemon ignores SIGHUP from the moment it runs.
    let signals = Signals::install().context("installing signal handlers")?;
    if !worktree::is_git_repo(&opts.repo).await {
        anyhow::bail!("{} is not a git repository", opts.repo.display());
    }
    let ws = Workspace::new(opts.repo.clone(), opts.workspace.clone());
    ws.ensure_dirs().context("creating workspace directories")?;
    let mut config = Config::load_with_home(&opts.repo, overrides.bridle_home.as_deref())
        .context("loading .bridle/config.toml")?;
    let workflow_note = ensure_own_workflow(&opts.repo, &overrides, &mut config).await;
    config.workflow_root(&opts.repo)?;
    // An unset `[branches] integration` means `main`; a repo on `master` would otherwise
    // fail every spawn with `invalid reference` (g3ck). No guessing from HEAD.
    if !config.branches.integration_set
        && !worktree::branch_exists(&opts.repo, &config.branches.integration).await?
    {
        anyhow::bail!(
            "branch `{0}` doesn't exist in {1}: set `branches.integration` in \
             .bridle/config.toml to this project's integration branch",
            config.branches.integration,
            opts.repo.display()
        );
    }
    let project = opts.project.clone().unwrap_or_else(|| {
        opts.repo
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "bridle".to_string())
    });

    refuse_if_already_running(&project, &ws)?;

    let store = Store::open(ws.db()).await.context("opening the store")?;
    ensure_human_token(&store, &ws).await?;

    // Fetch before anything is written, so a clone on a new machine adopts origin's state
    // rather than diverging from it, and so a project another host owns is refused (hw6c).
    // Never touched when the project doesn't push (we2r).
    let names = match &overrides.host {
        Some(h) => vec![h.clone()],
        None => bridle_api::machines::owner_names(
            overrides
                .bridle_home
                .as_deref()
                .unwrap_or(&discovery::bridle_home()),
        ),
    };
    if config.state_push {
        let outcome = state_branch::StateBranch::fetch_and_check_owner(
            &ws.repo,
            &ws.state_branch_dir(),
            &project,
            &names,
            false,
        )
        .await?;
        tracing::info!("state branch at start: {}", outcome.describe());
    }
    let state_branch = state_branch::StateBranch::open(&ws.repo, &ws.state_branch_dir())
        .await
        .context("opening the state branch")?;
    let state_branch = if config.state_push {
        let sb = state_branch.with_push(state_branch::PUSH_DEBOUNCE);
        sb.claim_owner(&names[0], chrono::Utc::now())
            .context("recording this host as the project's owner")?;
        // The pre-push owner check (8z7j) reads `owner.toml` from the state branch: a take-over
        // must have committed it before the daemon serves, not at some later flush.
        sb.flush_now().await.context("committing the owner file")?;
        sb
    } else {
        state_branch
    };
    let task_prefix = config
        .task_prefix
        .clone()
        .unwrap_or_else(|| config::default_task_prefix(&project));
    let tasks = tasks::TicketManager::open(
        store.clone(),
        state_branch,
        task_prefix.clone(),
        config.claim_lease_after,
    )
    .await
    .context("loading tasks")?
    .with_settle(config.tasks_settle)
    .with_tickets_dir(ws.repo.join("docs/tickets"));
    tasks
        .backfill_handovers()
        .await
        .context("writing existing handover notes to the state branch")?;
    let built = tasks
        .migrate_planned_with_branch_to_built()
        .await
        .context("moving finished planned tasks to built")?;
    if !built.is_empty() {
        tracing::info!(tasks = ?built, "planned tasks with a branch and commit are now built");
    }

    let emitter = Emitter::new(store.clone());
    reconcile(&store, &emitter)
        .await
        .context("reconciling running agents")?;
    // The daily loop below waits a day before its first tick.
    let _ = store
        .prune_events(Utc::now() - chrono::Duration::days(EVENT_RETENTION_DAYS))
        .await;
    let _ = store
        .prune_handovers(Utc::now() - chrono::Duration::days(EVENT_RETENTION_DAYS))
        .await;

    let machines = bridle_api::machines::MachineMap::load(
        overrides
            .bridle_home
            .as_deref()
            .unwrap_or(&discovery::bridle_home()),
    )
    .context("reading the machine config")?;
    let configured_port = this_machine_port(&machines, &project);
    let tailscale_wanted = opts.listen.is_none() && configured_port.is_some() && !config.listen_set;
    let tailscale = if tailscale_wanted {
        tailscale_ip().await
    } else {
        None
    };
    let addrs = bind_addrs(
        opts.listen,
        config.listen_set.then_some(config.listen),
        configured_port,
        config.listen,
        tailscale,
    );
    let mut listeners = Vec::new();
    for addr in &addrs {
        listeners.push(
            tokio::net::TcpListener::bind(addr)
                .await
                .with_context(|| format!("binding {addr}"))?,
        );
    }
    let late_tailscale = tailscale_wanted && tailscale.is_none();
    if late_tailscale {
        tracing::info!("no Tailscale address found: listening on loopback only, will keep looking");
    }
    let bound = listeners[0].local_addr().context("reading bound address")?;
    let url = format!("http://{bound}");
    for l in &listeners {
        let a = l.local_addr().context("reading bound address")?;
        if !a.ip().is_loopback() {
            tracing::warn!(bound = %a, "daemon listens beyond loopback: every request from another machine needs a bearer token, reads included");
        }
    }

    let info = DaemonInfo {
        project: project.clone(),
        workspace: ws.workspace.to_string_lossy().into_owned(),
        repo: ws.repo.to_string_lossy().into_owned(),
        url: url.clone(),
        pid: std::process::id() as i32,
        started_at: Utc::now(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        task_prefix: Some(task_prefix),
    };
    // The registry first: `daemon.json` is what says this daemon is up, and whoever acts on that
    // must already find it by `--project` (br-b2rx).
    if overrides.write_registry {
        discovery::write_registry(&info).context("writing registry entry")?;
    }
    discovery::write_daemon_json(&ws.workspace, &info).context("writing daemon.json")?;
    // Serving: an upgrade that brought us here stands.
    rollback::clear(&ws);

    let _ = emitter
        .emit(
            event_kind::DAEMON_STARTED,
            "system".to_string(),
            None,
            json!({}),
        )
        .await;

    let governor_handle: governor::GovernorHandle =
        std::sync::Arc::new(std::sync::Mutex::new(governor::GovernorSnapshot::default()));
    let manager = AgentManager::new(
        store.clone(),
        ws.clone(),
        config.clone(),
        overrides.claude_program.clone(),
        url.clone(),
        project.clone(),
        emitter.clone(),
        governor_handle.clone(),
    );
    let held_tokens = discovery::credentials_for_project(&discovery::credentials_path(), &project);
    let start_incidents = orchestrator::RealIncidents {
        manager: manager.clone(),
        emitter: emitter.clone(),
    };
    warn_if_role_tokens_rejected(&store, &project, &held_tokens, &start_incidents).await;
    if cfg!(target_os = "macos")
        && let Some(addr) = listeners
            .iter()
            .filter_map(|l| l.local_addr().ok())
            .find(|a| !a.ip().is_loopback())
    {
        let incidents = orchestrator::RealIncidents {
            manager: manager.clone(),
            emitter: emitter.clone(),
        };
        tokio::spawn(async move {
            let home = discovery::bridle_home();
            probe_own_address(addr, &incidents, &PROBE_WAITS, |a| {
                let home = home.clone();
                async move { bridle_api::probe::ask_peers(&home, a).await }
            })
            .await
        });
    }
    // A project drain's hold outlives a restart (yt5v); absent means no hold.
    if store.get_meta(PROJECT_HELD_KEY).await?.as_deref() == Some("1") {
        manager.set_held(true);
    }
    let governor = Governor::new(
        store.clone(),
        manager.clone(),
        emitter.clone(),
        config.budget.clone(),
        overrides.claude_program.clone(),
        ws.clone(),
        governor_handle,
        overrides.usage_http.clone(),
        overrides.governor_poll_interval_normal,
        overrides.governor_poll_interval_above_hold,
    );

    let wakes = wake::Wakes::new(store.clone());
    let waiters = wake::Waiters::new(Utc::now());
    let handover: std::sync::Arc<orchestrator::Handover> = Default::default();
    // A hold set before a restart still holds (br-8fsx).
    if let Some(hold) = store
        .get_meta(server::HOLD_META_KEY)
        .await?
        .and_then(|j| serde_json::from_str(&j).ok())
    {
        handover.set_hold(Some(hold));
    }
    let sessions = sessions::Sessions::new(
        overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home),
        ws.sessions_json(),
        config.sessions.clone(),
        emitter.clone(),
        store.clone(),
    );
    // Tests that start a daemon without a real binary to restart with just don't restart.
    let sessions = std::sync::Arc::new(match std::env::current_exe() {
        Ok(exe) if overrides.bridle_home.is_none() => sessions.with_restart(exe, opts.repo.clone()),
        _ => sessions,
    });
    let gh: std::sync::Arc<dyn ci::Gh> = overrides
        .upgrade
        .gh
        .clone()
        .unwrap_or_else(|| std::sync::Arc::new(ci::RealGh::new(ws.repo.clone())));
    let upgrader = upgrade::Upgrader::new(
        gh.clone(),
        overrides.upgrade.build.clone(),
        overrides.upgrade.preflight.clone(),
        overrides.upgrade.releases.clone(),
        overrides.upgrade.installed.clone(),
    );
    let ci = ci::CiWatcher::new(
        config.ci.github,
        config.branches.integration.clone(),
        gh,
        store.clone(),
        manager.clone(),
        emitter.clone(),
    );

    let disk = disk::DiskMonitor::new(
        ws.clone(),
        config.disk.min_free_gb,
        emitter.clone(),
        manager.clone(),
        store.clone(),
        tasks.clone(),
        config.branches.integration.clone(),
    );

    // Landings of a previous run are over (br-wnuf).
    for b in
        integrator::sweep_scratch_branches(&ws.repo, &ws.workspace.join("integration"), &[]).await
    {
        tracing::info!(branch = %b, "deleted leftover integration scratch branch");
    }

    let divergence_watch = divergence::DivergenceWatch::new(
        ws.repo.clone(),
        config.branches.integration.clone(),
        emitter.clone(),
        manager.clone(),
    );

    let auto_push = autopush::AutoPush::new(
        ws.repo.clone(),
        project.clone(),
        config.branches.integration.clone(),
        emitter.clone(),
        manager.clone(),
    );

    let load_watch = load::LoadWatch::new(
        config.machine.load_per_core,
        config.machine.load_quiet_below,
        config.machine.load_note_gap,
        overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home),
        Box::new(load::SystemLoad),
        manager.clone(),
    );

    manager.set_tasks(tasks.clone());
    run_autostart_and_resume(&store, &config, &manager).await;
    restart::resume_all(
        &store,
        &manager,
        &wakes,
        &ws.repo,
        &config.branches.integration,
    )
    .await;

    if let Some(text) = workflow_note {
        wakes
            .push(bridle_api::types::WakeReason {
                reason: "upgrade_failed".to_string(),
                text: format!("workflow ({project}): {text}"),
                detail: serde_json::json!({"stage": "workflow_checkout"}),
            })
            .await;
    }

    if let Some(text) = rollback::take_notice(&ws) {
        let _ = emitter
            .emit(
                bridle_api::types::event_kind::UPGRADE_ROLLED_BACK,
                "system".to_string(),
                None,
                serde_json::json!({"error": text}),
            )
            .await;
        wakes
            .push(bridle_api::types::WakeReason {
                reason: "upgrade_failed".to_string(),
                text: format!("upgrade ({project}): {text}"),
                detail: serde_json::json!({"stage": "rolled_back"}),
            })
            .await;
    }

    if let Some(error) = restart_error {
        let text = format!("restart failed ({error}); the daemon is still running the old binary");
        let _ = emitter
            .emit(
                bridle_api::types::event_kind::RESTART_FAILED,
                "system".to_string(),
                None,
                serde_json::json!({"error": error}),
            )
            .await;
        wakes
            .push(bridle_api::types::WakeReason {
                reason: "restart_failed".to_string(),
                text,
                detail: serde_json::json!({"error": error}),
            })
            .await;
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let restart_requested = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    let queue_nudge = queue_nudge::QueueNudge::new(
        store.clone(),
        manager.clone(),
        overrides.queue_nudge_debounce,
    );
    let settle_wake = queue_nudge::SettleWake::new(queue_nudge.clone(), tasks.clone());
    let open_watch = open_watch::OpenWatch::new(
        project.clone(),
        store.clone(),
        manager.clone(),
        tasks.clone(),
        emitter.clone(),
        overrides.open_watch_debounce,
        config.tasks_open_stale,
    );
    let stage_watch = stage_watch::StageWatch::new(
        store.clone(),
        manager.clone(),
        tasks.clone(),
        ws.repo.join("docs/tickets"),
        config.stages_timeout,
    );
    let outbox = outbox::Outbox::new(
        store.clone(),
        overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home),
        project.clone(),
        outbox::notifier(store.clone(), manager.clone()),
    )
    .with_report_after(config.messages.undelivered_report);
    let doc_watch = doc_watch::DocWatcher::new(
        store.clone(),
        manager.clone(),
        ws.repo.clone(),
        config.review.clone(),
    )
    .with_outbox(outbox.clone())
    // A project that doesn't push has no owner file; its one clone is the owner.
    .with_owner(!config.state_push || state_branch::owned_by(&ws.state_branch_dir(), &names));
    let state = server::AppState {
        store: store.clone(),
        manager: manager.clone(),
        emitter: emitter.clone(),
        workspace: ws.clone(),
        project: project.clone(),
        token_watch: std::sync::Arc::default(),
        repo: ws.repo.to_string_lossy().into_owned(),
        url: url.clone(),
        version: info.version.clone(),
        started_at: info.started_at,
        pid: info.pid,
        shutdown_tx: shutdown_tx.clone(),
        restart_requested: restart_requested.clone(),
        upgrader,
        governor: governor.clone(),
        ci: ci.clone(),
        wakes: wakes.clone(),
        waiters: waiters.clone(),
        unread_note_after: overrides.unread_note_after,
        handover: handover.clone(),
        sessions: sessions.clone(),
        tasks: tasks.clone(),
        doc_watch: doc_watch.clone(),
        integration: config.branches.integration.clone(),
        ports: config.ports.clone(),
        stop_grace: config.stop_grace,
        bridle_home: overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home),
        integration_check: config.integration.check.clone(),
        check_skip_paths: config.integration.check_skip_paths.clone(),
        check_setup: config.setup.clone().map(|c| (c, config.setup_timeout)),
        warm_build: warm_build::WarmBuild::new(
            config.integration.warm_build.clone(),
            ws.workspace.join("integration"),
        ),
        landing: Default::default(),
        lands: Default::default(),
        queue_nudge: queue_nudge.clone(),
        open_watch: open_watch.clone(),
        outbox,
        self_upgrade: config.self_upgrade,
        release_repo: config.release_repo.clone(),
        self_upgrade_min_interval: config.self_upgrade_min_interval,
        drain_wake_after: overrides.drain_wake_after,
        schedule_timezone: config.schedule_timezone.clone(),
    };
    wakes.set_outbox(state.outbox.clone());
    let tick_state = state.clone();
    let lands_handle = state.lands.clone();
    let app = server::router(state);

    // The axum listener must close only after the cleanup sequence below
    // (through removing daemon.json) has finished, not merely when
    // `shutdown_rx` flips — otherwise a client polling health() can see the
    // listener go away and conclude shutdown is done while daemon.json still
    // exists.
    let (serve_shutdown_tx, serve_shutdown_rx) = watch::channel(false);
    let serve_task = tokio::spawn(async move {
        let mut set = tokio::task::JoinSet::new();
        for listener in listeners {
            set.spawn(serve_listener(
                listener,
                app.clone(),
                serve_shutdown_rx.clone(),
            ));
        }
        // Tailscale was not up at start (boot, WSL restart): keep looking for it, then serve it
        // beside the others.
        if let (true, Some(port)) = (late_tailscale, configured_port) {
            let (app, rx) = (app.clone(), serve_shutdown_rx.clone());
            set.spawn(async move {
                let found = bind_when_tailscale_up(
                    tailscale_ip,
                    port,
                    TAILSCALE_RETRY_EVERY,
                    TAILSCALE_RETRY_FOR,
                    rx.clone(),
                )
                .await;
                if let Some(listener) = found {
                    serve_listener(listener, app, rx).await;
                }
            });
        }
        while set.join_next().await.is_some() {}
    });

    // Tells the peers we are up so they flush what they hold for us; the loop below retries our
    // own queues and notices a sleep.
    tokio::spawn(tick_state.outbox.clone().ping_peers());
    // Run once at once: whatever came due while the daemon was down fires now.
    schedule_tick(&tick_state).await;
    let schedule_task = spawn_loop(shutdown_rx.clone(), schedule::TICK, {
        let state = tick_state.clone();
        move || {
            let state = state.clone();
            async move { schedule_tick(&state).await }
        }
    });
    let unread_every = overrides.unread_note_after.min(orchestrator::TICK_INTERVAL);
    let unread_task = spawn_loop(shutdown_rx.clone(), unread_every, {
        let state = tick_state.clone();
        move || {
            let state = state.clone();
            async move { server::note_unread(&state).await }
        }
    });
    let outbox_task = spawn_loop(shutdown_rx.clone(), outbox::TICK, {
        let outbox = tick_state.outbox.clone();
        move || {
            let outbox = outbox.clone();
            async move { outbox.tick().await }
        }
    });
    let stall_task = spawn_loop(shutdown_rx.clone(), overrides.stall_check_interval, {
        let manager = manager.clone();
        let home = overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home);
        move || {
            let manager = manager.clone();
            let home = home.clone();
            async move {
                manager.tick_stall_check().await;
                manager.tick_context_check().await;
                // Locked focus hours: advisors don't run (ticket cvaq). Cheap when unconfigured.
                let _ = tokio::task::spawn_blocking(move || {
                    focus::stop_advisors_if_locked(&home, chrono::Local::now());
                })
                .await;
            }
        }
    });
    let tracker_task = spawn_loop(shutdown_rx.clone(), overrides.tracker_interval, {
        let manager = manager.clone();
        move || {
            let manager = manager.clone();
            async move { manager.tick_tracker().await }
        }
    });
    let governor_task = spawn_loop(shutdown_rx.clone(), overrides.governor_interval, {
        let governor = governor.clone();
        move || {
            let governor = governor.clone();
            async move { governor.tick().await }
        }
    });
    let release_state = tick_state.clone();
    // The first look now, not a tick from now: `bridle ci` has no result until it (br-tksz).
    tokio::spawn({
        let ci = ci.clone();
        async move { ci.tick().await }
    });
    let ci_task = spawn_loop(shutdown_rx.clone(), overrides.ci_tick_interval, {
        let ci = ci.clone();
        move || {
            let ci = ci.clone();
            let state = tick_state.clone();
            async move {
                ci.tick().await;
                // A release daemon's upgrade ticks below, apart from this loop (br-66qq).
                if state.self_upgrade == config::SelfUpgrade::Main {
                    server::self_upgrade_tick(&state).await;
                }
            }
        }
    });
    // Its own loop: `gh` and `git` in the CI tick have no timeout, and one that hangs would
    // otherwise stop the release check for good with nothing in the log (br-66qq).
    let release_upgrade_task = (config.self_upgrade == config::SelfUpgrade::Release).then(|| {
        let state = release_state;
        spawn_loop(shutdown_rx.clone(), overrides.ci_tick_interval, move || {
            let state = state.clone();
            async move { server::self_upgrade_tick(&state).await }
        })
    });
    let prune_task = spawn_loop(shutdown_rx.clone(), Duration::from_secs(24 * 60 * 60), {
        let store = store.clone();
        move || {
            let store = store.clone();
            async move {
                let cutoff = Utc::now() - chrono::Duration::days(EVENT_RETENTION_DAYS);
                let _ = store.prune_events(cutoff).await;
                let _ = store.prune_handovers(cutoff).await;
            }
        }
    });
    let task_flush_task = spawn_loop(shutdown_rx.clone(), overrides.task_flush_interval, {
        let tasks = tasks.clone();
        move || {
            let tasks = tasks.clone();
            async move {
                if let Err(e) = tasks.flush_now().await {
                    tracing::warn!(error = %e, "flushing the task state branch failed");
                }
            }
        }
    });
    // spawn_loop sleeps before its first tick, so this never runs ahead of start-up.
    let settle_wake_task = spawn_loop(shutdown_rx.clone(), overrides.settle_wake_interval, {
        let tasks = tasks.clone();
        let tickets_dir = ws.repo.join("docs/tickets");
        move || {
            let tasks = tasks.clone();
            let tickets_dir = tickets_dir.clone();
            let settle_wake = settle_wake.clone();
            let open_watch = open_watch.clone();
            let stage_watch = stage_watch.clone();
            async move {
                settle_wake.tick().await;
                open_watch.tick().await;
                let (_, _, readied) = tasks.sync_ticket_links(&tickets_dir).await;
                for task in readied {
                    open_watch.auto_readied(&task).await;
                }
                stage_watch.tick().await;
            }
        }
    });
    let doc_watch_task = spawn_loop(shutdown_rx.clone(), overrides.doc_watch_interval, {
        move || {
            let doc_watch = doc_watch.clone();
            async move { doc_watch.tick().await }
        }
    });
    let claim_lease_task = spawn_loop(shutdown_rx.clone(), overrides.claim_lease_check_interval, {
        let tasks = tasks.clone();
        move || {
            let tasks = tasks.clone();
            async move { tasks.tick_claim_lease_check(Utc::now()).await }
        }
    });
    let ports_task = spawn_loop(shutdown_rx.clone(), overrides.port_check_interval, {
        let store = store.clone();
        move || {
            let store = store.clone();
            async move { ports::tick(&store).await }
        }
    });
    // A zero interval turns the monitor off.
    let disk_task = (!config.disk.check_interval.is_zero()).then(|| {
        spawn_loop(shutdown_rx.clone(), config.disk.check_interval, {
            let disk = disk.clone();
            move || {
                let disk = disk.clone();
                async move { disk.tick().await }
            }
        })
    });
    let divergence_task = overrides.load_watch.then(|| {
        spawn_loop(shutdown_rx.clone(), divergence::INTERVAL, {
            let divergence_watch = divergence_watch.clone();
            move || {
                let divergence_watch = divergence_watch.clone();
                async move { divergence_watch.tick().await }
            }
        })
    });
    // Only a daemon that holds the project's ownership gets here with `[state] push` on (it
    // refused to start otherwise); `push = false` turns the automatic push off with the rest.
    let auto_push_task = (overrides.load_watch && config.state_push).then(|| {
        spawn_loop(shutdown_rx.clone(), autopush::INTERVAL, {
            let auto_push = auto_push.clone();
            move || {
                let auto_push = auto_push.clone();
                async move { auto_push.tick().await }
            }
        })
    });
    let load_task = (overrides.load_watch && !config.machine.check_interval.is_zero()).then(|| {
        spawn_loop(shutdown_rx.clone(), config.machine.check_interval, {
            let load_watch = load_watch.clone();
            move || {
                let load_watch = load_watch.clone();
                async move { load_watch.tick().await }
            }
        })
    });
    // Only the machine's home project may run an orchestrator (br-7ytg): elsewhere the config is
    // ignored. Nothing already running is touched; this only stops a new supervisor.
    let orchestrator_enabled = config.orchestrator.enabled && {
        let mh = bridle_api::machines::machine_home(
            &overrides
                .bridle_home
                .clone()
                .unwrap_or_else(discovery::bridle_home),
        );
        let is_home = mh.is_home(&project);
        if !is_home {
            tracing::error!(
                project = %project,
                home = mh.home.as_deref().unwrap_or("none"),
                "[orchestrator] is enabled but this project is not the machine's home project; \
                 ignoring it, no orchestrator will be started here. Set `enabled = false` and run \
                 `bridle up` (it starts the orchestrator in the home). See `bridle doctor`."
            );
        }
        is_home
    };
    // br-y3xg: only the home daemon watches the others (it is the one every machine has).
    let daemon_watch_task = (overrides.load_watch && {
        let home = overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home);
        bridle_api::machines::machine_home(&home).is_home(&project)
    })
    .then(|| {
        let home = overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home);
        let watch = std::sync::Arc::new(daemon_watch::DaemonWatch::new(
            home.clone(),
            home.join("daemons"),
            project.clone(),
        ));
        let (manager, emitter) = (manager.clone(), emitter.clone());
        spawn_loop(shutdown_rx.clone(), daemon_watch::INTERVAL, move || {
            let watch = watch.clone();
            let incidents = orchestrator::RealIncidents {
                manager: manager.clone(),
                emitter: emitter.clone(),
            };
            async move { watch.tick(&incidents, std::time::Instant::now()).await }
        })
    });
    let orchestrator_task = orchestrator_enabled.then(|| {
        let home = overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home);
        let launcher =
            orchestrator::launch_line(config.orchestrator.launcher.as_deref(), &project, &ws.repo);
        let sup = orchestrator::real(
            home,
            launcher,
            &config.orchestrator,
            waiters.clone(),
            handover.clone(),
            wakes.clone(),
            manager.clone(),
            emitter.clone(),
        );
        spawn_loop(
            shutdown_rx.clone(),
            orchestrator::TICK_INTERVAL,
            move || {
                let sup = sup.clone();
                async move { sup.tick(Utc::now()).await }
            },
        )
    });
    // The baseline (cursor at the tail, main's head) is taken now, not a tick from now.
    wakes.tick(Utc::now()).await;
    let wake_task = spawn_loop(shutdown_rx.clone(), orchestrator::TICK_INTERVAL, {
        let wakes = wakes.clone();
        move || {
            let wakes = wakes.clone();
            async move { wakes.tick(Utc::now()).await }
        }
    });
    // Cannot fail startup: it only reads files and emits events.
    let sessions_task = spawn_loop(shutdown_rx.clone(), orchestrator::TICK_INTERVAL, {
        let sessions = sessions.clone();
        let waiters = waiters.clone();
        let grace = config.orchestrator.waiter_grace;
        let incidents = orchestrator::RealIncidents {
            manager: manager.clone(),
            emitter: emitter.clone(),
        };
        move || {
            let sessions = sessions.clone();
            let waiters = waiters.clone();
            let incidents = orchestrator::RealIncidents {
                manager: incidents.manager.clone(),
                emitter: incidents.emitter.clone(),
            };
            async move {
                sessions.tick().await;
                sessions
                    .check_waiters(&waiters, grace, Utc::now(), &incidents)
                    .await;
            }
        }
    });
    let restart_at = std::sync::Arc::new(restart_at::RestartAt::new(
        overrides
            .bridle_home
            .clone()
            .unwrap_or_else(discovery::bridle_home),
        project.clone(),
        sessions.clone(),
        emitter.clone(),
        store.clone(),
    ));
    let restart_at_task = spawn_loop(shutdown_rx.clone(), orchestrator::TICK_INTERVAL, {
        move || {
            let restart_at = restart_at.clone();
            async move { restart_at.tick(chrono::Local::now()).await }
        }
    });
    let signal_task = signals.listen(shutdown_tx.clone());

    let waiters_for_stop = waiters.clone();
    let manager_handle = manager.clone();
    let join_handle = tokio::spawn(async move {
        let mut rx = shutdown_rx;
        let _ = rx.wait_for(|v| *v).await;

        // Before anything else shuts down, so a waiter learns why it ended.
        let (reason, waiters_ended) = waiters_for_stop.announce_stop("shutting down");
        let _ = emitter
            .emit(
                event_kind::DAEMON_STOPPING,
                "system".to_string(),
                None,
                json!({"reason": reason, "waiters_ended": waiters_ended}),
            )
            .await;
        let cap = config.stop_grace + Duration::from_secs(5);
        let n = manager.running_ids().len();
        if n > 0 {
            tracing::info!(
                "stopping {n} agent{} (up to {}s)...",
                if n == 1 { "" } else { "s" },
                cap.as_secs()
            );
        }
        manager.stop_all(cap).await;

        // Best-effort: flush whatever's pending on the state branch so a
        // clean shutdown doesn't wait up to `task_flush_interval` to become
        // durable there. A crash instead of a clean shutdown still relies
        // on the next flush after restart, per the batching trade-off
        // (docs/design/storage.md).
        if let Err(e) = tasks.flush_now().await {
            tracing::warn!(error = %e, "flushing the task state branch on shutdown failed");
        }
        tasks.push_on_shutdown(Duration::from_secs(10)).await;

        let _ = discovery::remove_registry(&project);
        let _ = std::fs::remove_file(ws.daemon_json());

        let _ = serve_shutdown_tx.send(true);
        // Open connections (SSE streams end on shutdown, but anything else
        // slow) must not keep the process alive indefinitely.
        if tokio::time::timeout(Duration::from_secs(5), serve_task)
            .await
            .is_err()
        {
            tracing::warn!("http server did not drain within 5s of shutdown; exiting anyway");
        }
        signal_task.abort();
        stall_task.abort();
        outbox_task.abort();
        unread_task.abort();
        schedule_task.abort();
        tracker_task.abort();
        governor_task.abort();
        ci_task.abort();
        if let Some(t) = release_upgrade_task {
            t.abort();
        }
        if let Some(t) = auto_push_task {
            t.abort();
        }
        if let Some(t) = load_task {
            t.abort();
        }
        if let Some(t) = divergence_task {
            t.abort();
        }
        if let Some(t) = daemon_watch_task {
            t.abort();
        }
        if let Some(t) = disk_task {
            t.abort();
        }
        if let Some(t) = orchestrator_task {
            t.abort();
        }
        prune_task.abort();
        task_flush_task.abort();
        settle_wake_task.abort();
        doc_watch_task.abort();
        claim_lease_task.abort();
        ports_task.abort();
        wake_task.abort();
        sessions_task.abort();
        restart_at_task.abort();
    });

    Ok(RunningDaemon {
        url,
        info,
        manager: manager_handle,
        lands: lands_handle,
        shutdown_tx,
        restart_requested,
        join_handle,
    })
}

fn refuse_if_already_running(project: &str, ws: &Workspace) -> anyhow::Result<()> {
    for d in discovery::list_registry() {
        if d.project == project && Path::new(&d.workspace) != ws.workspace {
            anyhow::bail!(
                "a daemon for project '{project}' is already running at workspace {} (pid {})",
                d.workspace,
                d.pid
            );
        }
    }
    if let Ok(existing) = discovery::read_daemon_json(&ws.workspace)
        && discovery::daemon_alive(&existing)
    {
        anyhow::bail!(
            "a daemon for project '{}' is already running for this workspace {} (pid {})",
            existing.project,
            ws.workspace.display(),
            existing.pid
        );
    }
    Ok(())
}

/// br-nbgp: the credentials file holds role tokens for this project and the store accepts none of
/// them (a database replaced or rebuilt under a running daemon). Every role would fail with a bare
/// 401, so say what fixes it.
async fn warn_if_role_tokens_rejected(
    store: &Store,
    project: &str,
    held: &[(String, String)],
    incidents: &impl orchestrator::Incidents,
) {
    if let Some(roles) = rejected_roles(store, held).await {
        tracing::warn!(
            project,
            roles = %roles,
            "none of the role tokens in credentials.toml is accepted by this database; \
             run `bridle token pair` to mint them again"
        );
        token_watch::raise(incidents, &roles).await;
    }
}

/// The incident text when the daemon cannot reach its own non-loopback address.
fn unreachable_text(addr: SocketAddr) -> String {
    format!(
        "This daemon cannot connect to its own address {addr} after a start. On macOS the likely \
         cause is the application firewall blocking the installed `bridle` until its \"Allow\" \
         dialog is answered (check the screen of the Mac, or the signature in the daemon log: \
         `installed binary signature before restart`). Other machines cannot reach this \
         project until then."
    )
}

fn unverified_text(addr: SocketAddr) -> String {
    format!(
        "Reachability unverified: no peer answered when this daemon's address {addr} was probed; \
         a same-host connect proves nothing on macOS, so a blocked application firewall would go \
         unnoticed. Upgrade the other machines' bridle, or check their daemons."
    )
}

/// Checks the daemon's own tailnet address a few times after start, from a peer machine when
/// one answers (a same-host connect is not filtered by the firewall, ticket 9qws); if it never
/// gets through, raises an incident naming the firewall (ticket 7bs2). The firewall blocks
/// incoming connections silently, so this is the only way the daemon notices.
async fn probe_own_address<F: Future<Output = Option<bool>>>(
    addr: SocketAddr,
    incidents: &impl orchestrator::Incidents,
    waits: &[Duration],
    ask: impl Fn(SocketAddr) -> F,
) {
    match bridle_api::probe::reachable(addr, waits, ask).await {
        Verdict::Reachable => return,
        Verdict::Unverified => {
            // Lower grade than a block: recorded for the human, the orchestrator is not asked.
            tracing::warn!(%addr, "the daemon's reachability is unverified: no peer answered");
            incidents.record(&unverified_text(addr)).await;
            return;
        }
        Verdict::Blocked => {}
    }
    tracing::error!(%addr, "the daemon cannot reach its own address; firewall?");
    let text = unreachable_text(addr);
    incidents.record(&text).await;
    incidents.ask_orchestrator(&text).await;
}

/// The roles held, comma-joined, when there are some and the store rejects all of them.
async fn rejected_roles(store: &Store, held: &[(String, String)]) -> Option<String> {
    let roles: Vec<&(String, String)> = held.iter().filter(|(who, _)| who != "human").collect();
    if roles.is_empty() {
        return None;
    }
    for (_, token) in &roles {
        // A store error is not evidence of a lost token.
        if !matches!(store.authenticate(token).await, Ok(None)) {
            return None;
        }
    }
    Some(
        roles
            .iter()
            .map(|(who, _)| who.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    )
}

async fn ensure_human_token(store: &Store, ws: &Workspace) -> anyhow::Result<()> {
    match store.ensure_human_token().await? {
        Some(token) => {
            write_secret_file(&ws.human_token(), &token)?;
            tracing::info!(path = %ws.human_token().display(), "wrote human token");
        }
        None => {
            // The principal exists, but if the file is gone (e.g. workspace
            // state dir was cleaned) the token is unrecoverable: revoke and
            // re-mint.
            if !ws.human_token().is_file() {
                store.revoke_principal("human").await?;
                if let Some(token) = store.ensure_human_token().await? {
                    write_secret_file(&ws.human_token(), &token)?;
                    tracing::info!(path = %ws.human_token().display(), "re-minted human token");
                }
            }
        }
    }
    Ok(())
}

/// docs/design/agent-host/daemon.md, restart and recovery: kill any surviving process for a recorded
/// "running" agent, mark it `lost`, and put its `written` messages back to
/// `pending`.
async fn reconcile(store: &Store, emitter: &Emitter) -> anyhow::Result<()> {
    for ra in store.running_agents().await? {
        let alive = match tokio::task::spawn_blocking(containment::snapshot).await {
            Ok(Ok(snap)) => match (ra.pid, ra.pid_start.clone()) {
                (Some(pid), Some(start)) => snap
                    .iter()
                    .any(|p| p.pid == pid && p.start == start)
                    .then_some((pid, start)),
                _ => None,
            },
            _ => None,
        };
        if let Some((pid, start)) = alive {
            containment::terminate_group(pid, Duration::from_secs(3)).await;
            let mut tracker = containment::Tracker::new(pid, start);
            if let Ok(Ok(snap)) = tokio::task::spawn_blocking(containment::snapshot).await {
                tracker.update(&snap);
                containment::sweep(&mut tracker, &snap, Duration::from_secs(2)).await;
            }
        }
        store
            .set_agent_exit(
                &ra.id,
                ExitInfo {
                    code: None,
                    signal: None,
                    reason: "daemon_restart".to_string(),
                },
            )
            .await?;
        store.set_agent_state(&ra.id, AgentState::Lost).await?;
        let _ = emitter
            .emit(
                event_kind::AGENT_STATE,
                "system".to_string(),
                Some(ra.id.clone()),
                json!({"from": ra.state, "to": AgentState::Lost.as_str()}),
            )
            .await;
        let _ = emitter
            .emit(
                event_kind::AGENT_EXITED,
                "system".to_string(),
                Some(ra.id.clone()),
                json!({"code": null, "signal": null, "reason": "daemon_restart"}),
            )
            .await;
        for m in store
            .messages_for_agent(
                &ra.id,
                &[
                    bridle_api::types::MessageState::Written,
                    bridle_api::types::MessageState::Held,
                ],
            )
            .await?
        {
            store
                .set_message_state(&m.id, bridle_api::types::MessageState::Pending, Utc::now())
                .await?;
        }
    }
    Ok(())
}

async fn run_autostart_and_resume(store: &Store, config: &Config, manager: &AgentManager) {
    let system = Principal {
        id: "system".to_string(),
        kind: PrincipalKind::System,
    };
    let Ok(agents) = store.list_agents(true).await else {
        tracing::warn!("autostart lookup failed");
        return;
    };
    for (name, role) in &config.roles {
        // By role, not name: a manager named `manager-2` still counts.
        if role.autostart && !agents.iter().any(|a| &a.role == name) {
            let req = SpawnRequest {
                ticket: None,
                role: name.clone(),
                name: Some(name.clone()),
                prompt: None, // the role's start_prompt
                workdir: None,
                model: None,
                extra_allowed_tools: Vec::new(),
                extra_env: Vec::new(),
                ignore_budget: false,
                components: Vec::new(),
            };
            if let Err(e) = manager.spawn(req, &system).await {
                tracing::warn!(role = %name, error = %e, "autostart failed");
            }
        }
    }
    for a in agents {
        let resumable_after_restart = a.state == AgentState::Lost
            || (a.state == AgentState::Stopped
                && a.exit
                    .as_ref()
                    .is_some_and(|e| e.reason == supervisor::DAEMON_SHUTDOWN_REASON));
        if resumable_after_restart
            && config
                .roles
                .get(&a.role)
                .is_some_and(|r| r.resume_on_restart)
            && let Err(e) = manager.resume(&a.id, false, &system).await
        {
            tracing::warn!(agent = %a.id, error = %e, "resume-on-restart failed");
        }
    }
}

async fn schedule_tick(state: &server::AppState) {
    let fired = schedule::fire_due(&state.store, chrono::Utc::now(), |target, body| {
        let state = state.clone();
        async move { server::send_scheduled(&state, &target, &body).await }
    })
    .await;
    for f in fired {
        let kind = if f.missed {
            bridle_api::types::event_kind::SCHEDULE_MISSED_FIRED
        } else {
            bridle_api::types::event_kind::SCHEDULE_FIRED
        };
        let _ = state
            .emitter
            .emit(
                kind,
                "system".to_string(),
                None,
                serde_json::json!({"id": f.id, "target": f.target}),
            )
            .await;
    }
}

fn spawn_loop<F, Fut>(
    mut shutdown_rx: watch::Receiver<bool>,
    interval: Duration,
    mut tick: F,
) -> tokio::task::JoinHandle<()>
where
    F: FnMut() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send,
{
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(interval) => { tick().await; }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }
    })
}

/// Signal handlers, registered as soon as the daemon starts (registering
/// replaces the default action, so SIGHUP no longer kills it) and listened
/// to once the shutdown channel exists.
struct Signals {
    sigint: tokio::signal::unix::Signal,
    sigterm: tokio::signal::unix::Signal,
    sighup: tokio::signal::unix::Signal,
}

impl Signals {
    fn install() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Signals {
            sigint: signal(SignalKind::interrupt())?,
            sigterm: signal(SignalKind::terminate())?,
            sighup: signal(SignalKind::hangup())?,
        })
    }

    fn listen(self, tx: watch::Sender<bool>) -> tokio::task::JoinHandle<()> {
        let Signals {
            mut sigint,
            mut sigterm,
            mut sighup,
        } = self;
        tokio::spawn(async move {
            let mut rx = tx.subscribe();
            loop {
                tokio::select! {
                    _ = sigint.recv() => { tracing::warn!("shutdown requested: received SIGINT"); let _ = tx.send(true); break; }
                    _ = sigterm.recv() => { tracing::warn!("shutdown requested: received SIGTERM"); let _ = tx.send(true); break; }
                    _ = sighup.recv() => { tracing::info!("received SIGHUP; ignoring"); }
                    _ = rx.changed() => { if *rx.borrow() { break; } }
                }
            }
        })
    }
}

#[cfg(test)]
mod bind_tests {
    use super::*;
    use std::net::IpAddr;

    fn a(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }
    #[test]
    fn strip_deleted_only_drops_a_trailing_suffix() {
        let f = |s: &str| strip_deleted(s.into()).to_string_lossy().into_owned();
        assert_eq!(f("/usr/bin/bridle (deleted)"), "/usr/bin/bridle");
        assert_eq!(f("/usr/bin/bridle"), "/usr/bin/bridle");
        assert_eq!(f("/a (deleted)/bridle"), "/a (deleted)/bridle");
    }

    #[test]
    fn failed_exec_returns_instead_of_exiting() {
        let msg = exec_path(Path::new("/nonexistent/bridle-fpde"));
        assert!(msg.contains("failed"), "{msg}");
    }

    const DEFAULT: &str = "127.0.0.1:0";

    #[test]
    fn configured_port_binds_loopback_and_tailscale() {
        let ts: IpAddr = "100.64.0.7".parse().unwrap();
        let got = bind_addrs(None, None, Some(7402), a(DEFAULT), Some(ts));
        assert_eq!(got, vec![a("127.0.0.1:7402"), a("100.64.0.7:7402")]);
    }

    #[tokio::test]
    async fn late_tailscale_is_bound_once_it_appears() {
        let (_tx, rx) = watch::channel(false);
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let lookup = || {
            let n = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async move { (n >= 2).then(|| "127.0.0.1".parse::<IpAddr>().unwrap()) }
        };
        let l = bind_when_tailscale_up(
            lookup,
            0,
            Duration::from_millis(10),
            Duration::from_secs(10),
            rx,
        )
        .await
        .expect("bound once the address appeared");
        let addr = l.local_addr().unwrap();
        assert!(tokio::net::TcpStream::connect(addr).await.is_ok());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn tailscale_that_never_comes_up_is_given_up_on() {
        let (_tx, rx) = watch::channel(false);
        let got = bind_when_tailscale_up(
            || async { None },
            0,
            Duration::from_millis(10),
            Duration::from_millis(50),
            rx,
        )
        .await;
        assert!(got.is_none());
    }

    #[test]
    fn no_tailscale_is_loopback_only() {
        let got = bind_addrs(None, None, Some(7402), a(DEFAULT), None);
        assert_eq!(got, vec![a("127.0.0.1:7402")]);
    }

    #[test]
    fn listen_overrides_the_port() {
        let ts: IpAddr = "100.64.0.7".parse().unwrap();
        let cfg = Some(a("127.0.0.1:9000"));
        assert_eq!(
            bind_addrs(None, cfg, Some(7402), a(DEFAULT), Some(ts)),
            vec![a("127.0.0.1:9000")]
        );
        assert_eq!(
            bind_addrs(
                Some(a("127.0.0.1:9100")),
                cfg,
                Some(7402),
                a(DEFAULT),
                Some(ts)
            ),
            vec![a("127.0.0.1:9100")]
        );
    }

    #[test]
    fn unlisted_project_uses_the_default() {
        assert_eq!(
            bind_addrs(None, None, None, a(DEFAULT), None),
            vec![a(DEFAULT)]
        );
    }

    #[test]
    fn port_only_when_the_project_is_on_this_machine() {
        let m: bridle_api::machines::MachineMap = toml::from_str(
            r#"
            [machine]
            name = "mbp"
            [projects]
            here = { machine = "mbp", port = 7401 }
            there = { machine = "nuc", port = 7402 }
            "#,
        )
        .unwrap();
        assert_eq!(this_machine_port(&m, "here"), Some(7401));
        assert_eq!(this_machine_port(&m, "there"), None);
        assert_eq!(this_machine_port(&m, "other"), None);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct Said(StdMutex<Vec<String>>);

    impl orchestrator::Incidents for Said {
        async fn record(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
        async fn ask_orchestrator(&self, _text: &str) {}
    }

    #[tokio::test]
    async fn own_address_probe_raises_when_a_peer_cannot_connect_though_self_can() {
        let waits = [Duration::ZERO; 2];
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up = l.local_addr().unwrap();
        let said = Said::default();
        probe_own_address(up, &said, &waits, |_| async { Some(false) }).await;
        assert_eq!(said.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn own_address_probe_is_quiet_when_a_peer_reaches_it() {
        let said = Said::default();
        let up: SocketAddr = "127.0.0.1:9".parse().unwrap();
        probe_own_address(up, &said, &[Duration::ZERO], |_| async { Some(true) }).await;
        assert!(said.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn own_address_probe_says_unverified_once_when_no_peer_answers() {
        let waits = [Duration::ZERO; 2];
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up = l.local_addr().unwrap();
        let said = Said::default();
        probe_own_address(up, &said, &waits, |_| async { None }).await;
        let got = said.0.lock().unwrap().clone();
        assert_eq!(got.len(), 1);
        assert!(got[0].contains("unverified") && !got[0].contains("cannot connect"));
    }

    #[tokio::test]
    async fn own_address_probe_raises_when_unreachable_and_no_peer() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up = l.local_addr().unwrap();
        drop(l);
        let said = Said::default();
        probe_own_address(up, &said, &[Duration::ZERO; 2], |_| async { None }).await;
        let got = said.0.lock().unwrap().clone();
        assert_eq!(got.len(), 1);
        assert!(got[0].contains("firewall") && got[0].contains(&up.to_string()));
    }

    use super::*;

    #[test]
    fn already_running_error_names_project_and_workspace() {
        let tmp = tempfile::tempdir().expect("tmp");
        let ws = Workspace::new(tmp.path().join("repo"), Some(tmp.path().to_path_buf()));
        let info = bridle_api::types::DaemonInfo {
            project: "zz-eas4-proj".into(),
            workspace: tmp.path().to_string_lossy().into_owned(),
            repo: ws.repo.to_string_lossy().into_owned(),
            url: "http://127.0.0.1:1".into(),
            pid: std::process::id() as i32,
            started_at: chrono::Utc::now(),
            version: "0".into(),
            task_prefix: None,
        };
        discovery::write_daemon_json(tmp.path(), &info).expect("write");
        let e = refuse_if_already_running("zz-eas4-other", &ws)
            .unwrap_err()
            .to_string();
        assert!(e.contains("zz-eas4-proj"), "{e}");
        assert!(e.contains(&tmp.path().display().to_string()), "{e}");
    }

    #[test]
    fn a_reused_pid_is_not_a_running_daemon() {
        let tmp = tempfile::tempdir().expect("tmp");
        let ws = Workspace::new(tmp.path().join("repo"), Some(tmp.path().to_path_buf()));
        // daemon.json from "before the reboot", naming a pid that is live but started since.
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn");
        let info = bridle_api::types::DaemonInfo {
            project: "zz-68u2-proj".into(),
            workspace: tmp.path().to_string_lossy().into_owned(),
            repo: ws.repo.to_string_lossy().into_owned(),
            url: "http://127.0.0.1:1".into(),
            pid: child.id() as i32,
            started_at: chrono::Utc::now() - chrono::Duration::hours(1),
            version: "0".into(),
            task_prefix: None,
        };
        discovery::write_daemon_json(tmp.path(), &info).expect("write");
        let r = refuse_if_already_running("zz-68u2-proj", &ws);
        let _ = child.kill();
        let _ = child.wait();
        r.expect("a pid that started after daemon.json is not the daemon");
    }

    #[tokio::test]
    async fn role_tokens_the_store_lost_are_reported_and_a_restart_keeps_them() {
        let tmp = tempfile::tempdir().expect("tmp");
        let db = tmp.path().join("bridle.db");
        let store = Store::open(&db).await.expect("store");
        let token = store
            .create_external_token("aide", None)
            .await
            .expect("mint")
            .token;
        let held = vec![
            ("aide".to_string(), token),
            ("advisor".to_string(), "not-a-token".to_string()),
        ];
        assert_eq!(rejected_roles(&store, &held).await, None, "one is accepted");
        drop(store);

        // Reopening the same database (a restart) keeps the principal.
        let store = Store::open(&db).await.expect("reopen");
        assert_eq!(rejected_roles(&store, &held).await, None);

        // A database built fresh under the same credentials file accepts none.
        let fresh = Store::open(tmp.path().join("fresh.db"))
            .await
            .expect("fresh");
        assert_eq!(
            rejected_roles(&fresh, &held).await.as_deref(),
            Some("aide, advisor")
        );
        assert_eq!(rejected_roles(&fresh, &[]).await, None);
    }

    #[tokio::test]
    async fn role_tokens_rejected_at_start_raise_the_incident() {
        let tmp = tempfile::tempdir().expect("tmp");
        let fresh = Store::open(tmp.path().join("fresh.db")).await.expect("db");
        let held = vec![
            ("aide".to_string(), "lost-1".to_string()),
            ("advisor".to_string(), "lost-2".to_string()),
        ];
        let said = Said::default();
        warn_if_role_tokens_rejected(&fresh, "p", &held, &said).await;
        let got = said.0.lock().unwrap().clone();
        assert_eq!(got.len(), 1);
        assert!(got[0].contains("aide, advisor") && got[0].contains("`bridle token pair`"));

        // Nothing held, nothing raised.
        let quiet = Said::default();
        warn_if_role_tokens_rejected(&fresh, "p", &[], &quiet).await;
        assert!(quiet.0.lock().unwrap().is_empty());
    }
}
