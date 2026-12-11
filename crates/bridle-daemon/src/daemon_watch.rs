//! br-y3xg: the machine's home daemon watches the other project daemons on this machine. A
//! daemon that crash-loops under systemd or launchd (flume on remus: 8,000+ failed starts after a
//! reboot) can't raise an incident itself, so the home daemon does. Keyed on "not continuously up
//! for [`DOWN_AFTER`]", not on one failed probe: a restart-looping unit is briefly reachable now
//! and then. One incident per outage; a recovery note once it has been up for [`DOWN_AFTER`].
//! Nothing is restarted.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bridle_api::machines::MachineMap;
use bridle_api::types::DaemonInfo;

use crate::orchestrator::Incidents;

pub const INTERVAL: Duration = Duration::from_secs(30);
pub const DOWN_AFTER: Duration = Duration::from_secs(5 * 60);
const LOG_LINES: usize = 10;

/// A daemon this machine should be running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub project: String,
    pub port: u16,
    /// Where its `.bridle/daemon.log` is, when a registry file ever told us.
    pub workspace: Option<PathBuf>,
}

fn port_of(url: &str) -> Option<u16> {
    url.rsplit(':').next()?.trim_end_matches('/').parse().ok()
}

/// `[projects]` entries on this machine, plus registry files (read without pruning: a dead pid is
/// exactly the case to watch). Not `this_project`.
pub fn targets(home: &Path, registry: &Path, this_project: &str) -> Vec<Target> {
    let mut by: BTreeMap<String, Target> = BTreeMap::new();
    if let Ok(entries) = std::fs::read_dir(registry) {
        for e in entries.flatten() {
            let Ok(bytes) = std::fs::read(e.path()) else {
                continue;
            };
            let Ok(info) = serde_json::from_slice::<DaemonInfo>(&bytes) else {
                continue;
            };
            let Some(port) = port_of(&info.url) else {
                continue;
            };
            by.insert(
                info.project.clone(),
                Target {
                    project: info.project,
                    port,
                    workspace: Some(PathBuf::from(info.workspace)),
                },
            );
        }
    }
    if let Ok(map) = MachineMap::load(home) {
        let this = map.machine.name.clone();
        for (name, place) in &map.projects {
            if this.as_deref() != Some(place.machine.as_str()) {
                continue;
            }
            by.entry(name.clone())
                .and_modify(|t| t.port = place.port)
                .or_insert(Target {
                    project: name.clone(),
                    port: place.port,
                    workspace: None,
                });
        }
    }
    by.remove(this_project);
    by.into_values().collect()
}

async fn is_up(port: u16) -> bool {
    matches!(
        tokio::time::timeout(
            Duration::from_secs(3),
            tokio::net::TcpStream::connect(("127.0.0.1", port))
        )
        .await,
        Ok(Ok(_))
    )
}

fn log_tail(workspace: Option<&Path>) -> String {
    let Some(ws) = workspace else {
        return "(no daemon.log known: the daemon never registered)".to_string();
    };
    match std::fs::read_to_string(ws.join(".bridle/daemon.log")) {
        Ok(t) => {
            let lines: Vec<&str> = t.lines().collect();
            lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
        }
        Err(e) => format!("(cannot read {}/.bridle/daemon.log: {e})", ws.display()),
    }
}

#[derive(Default)]
struct State {
    /// First failed probe of the current unstable stretch.
    unstable_since: Option<Instant>,
    /// Start of the current run of successful probes.
    up_since: Option<Instant>,
    raised: bool,
}

pub struct DaemonWatch {
    home: PathBuf,
    registry: PathBuf,
    this_project: String,
    down_after: Duration,
    state: Mutex<HashMap<String, State>>,
}

impl DaemonWatch {
    pub fn new(home: PathBuf, registry: PathBuf, this_project: String) -> Self {
        Self::with_threshold(home, registry, this_project, DOWN_AFTER)
    }

    pub fn with_threshold(
        home: PathBuf,
        registry: PathBuf,
        this_project: String,
        down_after: Duration,
    ) -> Self {
        DaemonWatch {
            home,
            registry,
            this_project,
            down_after,
            state: Mutex::default(),
        }
    }

    pub async fn tick(&self, incidents: &impl Incidents, now: Instant) {
        let (home, registry, me) = (
            self.home.clone(),
            self.registry.clone(),
            self.this_project.clone(),
        );
        let found = tokio::task::spawn_blocking(move || targets(&home, &registry, &me))
            .await
            .unwrap_or_default();
        for t in found {
            let up = is_up(t.port).await;
            for text in self.observe(&t, up, now) {
                incidents.record(&text).await;
                incidents.ask_orchestrator(&text).await;
            }
        }
    }

    /// Advances one project's state; returns the notes to send (zero or one).
    fn observe(&self, t: &Target, up: bool, now: Instant) -> Vec<String> {
        let mut map = self.state.lock().expect("daemon watch lock");
        let s = map.entry(t.project.clone()).or_default();
        if up {
            let since = *s.up_since.get_or_insert(now);
            if now.duration_since(since) < self.down_after {
                return vec![];
            }
            s.unstable_since = None;
            if std::mem::take(&mut s.raised) {
                return vec![format!(
                    "Daemon recovered: project '{}' has been up for {} minutes.",
                    t.project,
                    self.down_after.as_secs() / 60
                )];
            }
            return vec![];
        }
        s.up_since = None;
        let since = *s.unstable_since.get_or_insert(now);
        let down_for = now.duration_since(since);
        if s.raised || down_for < self.down_after {
            return vec![];
        }
        s.raised = true;
        vec![format!(
            "Daemon down: project '{}' has not been continuously up for {} minutes (nothing \
             answers on port {}). Check its service (systemd `bridle-{}.service` or launchd) and \
             its log. Last lines of daemon.log:\n{}",
            t.project,
            down_for.as_secs() / 60,
            t.port,
            t.project,
            log_tail(t.workspace.as_deref())
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct Said(Mutex<Vec<String>>);
    impl Incidents for Arc<Said> {
        async fn record(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
        async fn ask_orchestrator(&self, _text: &str) {}
    }

    fn setup(port: u16) -> (tempfile::TempDir, DaemonWatch) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("config.toml"),
            format!(
                "[machine]\nname = \"m\"\n[machines]\nm = \"h\"\n[projects]\nflume = {{ machine = \"m\", port = {port} }}\nelsewhere = {{ machine = \"n\", port = 1 }}\n"
            ),
        )
        .unwrap();
        let w = DaemonWatch::with_threshold(
            d.path().to_path_buf(),
            d.path().join("daemons"),
            "m-home".into(),
            Duration::from_secs(60),
        );
        (d, w)
    }

    #[tokio::test]
    async fn down_daemon_raises_one_incident_and_clears_on_return() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let (d, w) = setup(port);
        // A registry file with a dead pid supplies the workspace and its log.
        let ws = d.path().join("ws");
        std::fs::create_dir_all(ws.join(".bridle")).unwrap();
        std::fs::write(ws.join(".bridle/daemon.log"), "boom 1\nboom 2\n").unwrap();
        std::fs::create_dir_all(d.path().join("daemons")).unwrap();
        let info = serde_json::json!({"project":"flume","workspace":ws,"repo":"/r",
            "url":format!("http://127.0.0.1:{port}"),"pid":1,"started_at":"2026-01-01T00:00:00Z","version":"x"});
        std::fs::write(d.path().join("daemons/flume.json"), info.to_string()).unwrap();

        let said = Arc::new(Said::default());
        let t0 = Instant::now();
        let at = |s| t0 + Duration::from_secs(s);
        w.tick(&said, at(0)).await;
        w.tick(&said, at(30)).await;
        assert!(said.0.lock().unwrap().is_empty(), "not down long enough");
        w.tick(&said, at(61)).await;
        w.tick(&said, at(120)).await;
        {
            let v = said.0.lock().unwrap();
            assert_eq!(v.len(), 1, "one incident, not one per check: {v:?}");
            assert!(
                v[0].contains("flume") && v[0].contains("boom 2"),
                "{}",
                v[0]
            );
        }
        // Back up: a brief blip does not clear it; a full threshold of uptime does.
        let l = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        w.tick(&said, at(150)).await;
        assert_eq!(said.0.lock().unwrap().len(), 1);
        w.tick(&said, at(220)).await;
        assert_eq!(said.0.lock().unwrap().len(), 2);
        assert!(said.0.lock().unwrap()[1].contains("recovered"));
        drop(l);
    }

    #[test]
    fn a_flapping_daemon_that_never_stays_up_still_raises() {
        let (_d, w) = setup(1);
        let t = Target {
            project: "flume".into(),
            port: 1,
            workspace: None,
        };
        let t0 = Instant::now();
        let at = |s| t0 + Duration::from_secs(s);
        assert!(w.observe(&t, false, at(0)).is_empty());
        assert!(w.observe(&t, true, at(20)).is_empty());
        assert!(w.observe(&t, false, at(40)).is_empty());
        assert_eq!(w.observe(&t, false, at(61)).len(), 1);
    }

    #[test]
    fn targets_skip_other_machines_and_this_project() {
        let (d, _w) = setup(5);
        let t = targets(d.path(), &d.path().join("daemons"), "m-home");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].project, "flume");
        assert!(targets(d.path(), &d.path().join("daemons"), "flume").is_empty());
    }
}
