//! `bridle daemon restart --upgrade` (docs/design/agent-host/daemon.md, "Upgrade"): find the newest commit
//! on the integration branch whose GitHub Actions runs are all green, build it, then the caller
//! restarts in place. The CI lookup is the CI watcher's [`Gh`]; the build command is injectable
//! so tests never run a real `cargo install`.

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bridle_api::types::{EventQuery, event_kind};
use chrono::{DateTime, Utc};
use tokio::process::Command;

use crate::ci::Gh;
use crate::paths::Workspace;
use crate::store::Store;
use crate::worktree;

/// `meta` key: the commit the last upgrade built and restarted into. The binary carries no commit
/// of its own, so this is what "newer than the running binary" is measured against; a daemon
/// that has never upgraded builds the newest green commit.
const BUILT_KEY: &str = "upgrade.built";
/// How far back from the tip to look for a green commit.
const LOOKBACK: usize = 30;
const BUILD_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// Cap on one self-check run, and how many runs a timeout gets. The checked binary is the
/// installed, re-signed one (br-mp9d), a fresh file whose first exec waits on macOS's policy scan
/// (syspolicyd); under build/test load that queue ran 45 s per exec, past the old 60 s cap with
/// retries that kill and restart the wait. Later runs are fast, so only a timeout is retried; a
/// real failure is not.
const CHECK_TIMEOUT: Duration = Duration::from_secs(180);
const CHECK_ATTEMPTS: usize = 3;
/// Lines of build output kept in a failure report.
const TAIL_LINES: usize = 15;

/// Commit mode builds `crates/bridle` from the project's repo, so it only makes sense in bridle's.
pub const NOT_BRIDLE_REPO: &str =
    "this project's repo isn't bridle; set `[daemon] self_upgrade = \"release\"`";

pub fn is_bridle_repo(repo: &Path) -> bool {
    repo.join("crates/bridle").is_dir()
}

/// Test hooks: canned CI status and a stand-in build command (program then args, run in the
/// checkout of the commit). `None` means the real `gh` and `cargo install --path crates/bridle`.
#[derive(Clone, Default)]
pub struct UpgradeHooks {
    pub gh: Option<Arc<dyn Gh>>,
    pub build: Option<Vec<String>>,
    /// Stand-in pre-flight (program then args). With `build` set and this not, none runs, so a
    /// test's stand-in build never execs the test binary.
    pub preflight: Option<Vec<String>>,
    /// Stand-in for GitHub's releases (`self_upgrade = "release"`).
    pub releases: Option<Arc<dyn crate::release::ReleaseSource>>,
    /// Stand-in for the installed binary's path, whose modification time is compared with the
    /// daemon's start. With `build` set and this not, the comparison never says "newer".
    pub installed: Option<std::path::PathBuf>,
}

impl fmt::Debug for UpgradeHooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpgradeHooks")
            .field("gh", &self.gh.is_some())
            .field("build", &self.build)
            .field("preflight", &self.preflight)
            .field("releases", &self.releases.is_some())
            .field("installed", &self.installed)
            .finish()
    }
}

#[derive(Clone)]
pub struct Upgrader {
    gh: Arc<dyn Gh>,
    build: Vec<String>,
    /// Sign the installed binary after the build: only for the real build, never a test's stand-in.
    sign: bool,
    preflight: Preflight,
    check_timeout: Duration,
    /// One upgrade at a time: it builds for minutes before it restarts.
    busy: Arc<AtomicBool>,
    /// The last commit an upgrade failed on (memory only), so the automatic trigger skips it.
    failed: Arc<Mutex<Option<String>>>,
    releases: Arc<dyn crate::release::ReleaseSource>,
    /// When GitHub was last asked for the newest release (memory only).
    last_poll: Arc<Mutex<Option<std::time::Instant>>>,
    /// The last candidate held back by the minimum interval (memory only), so it's logged once.
    deferred: Arc<Mutex<Option<String>>>,
    /// Where the installed binary is looked at; `None` is the live path (`exe_path`).
    installed: Option<std::path::PathBuf>,
    /// Whether the installed-binary comparison is on (off for a test's stand-in build).
    compare_installed: bool,
}

/// What an upgrade to the already-installed binary (built by another daemon) is recorded as.
/// Not a commit, so it never becomes the "last built" commit.
pub const INSTALLED: &str = "installed";

/// How a freshly built binary is checked before the daemon execs it.
#[derive(Clone)]
enum Preflight {
    /// `<installed bridle> serve --check` with the daemon's own repo and workspace.
    Real,
    Command(Vec<String>),
    Skip,
}

impl Upgrader {
    pub fn new(
        gh: Arc<dyn Gh>,
        build: Option<Vec<String>>,
        preflight: Option<Vec<String>>,
        releases: Option<Arc<dyn crate::release::ReleaseSource>>,
        installed: Option<std::path::PathBuf>,
    ) -> Self {
        let compare_installed = installed.is_some() || build.is_none();
        let preflight = match (preflight, build.is_some()) {
            (Some(c), _) => Preflight::Command(c),
            (None, true) => Preflight::Skip,
            (None, false) => Preflight::Real,
        };
        let sign = build.is_none();
        let build = build.unwrap_or_else(|| {
            ["cargo", "install", "--path", "crates/bridle"]
                .map(String::from)
                .to_vec()
        });
        Upgrader {
            gh,
            build,
            sign,
            preflight,
            check_timeout: CHECK_TIMEOUT,
            busy: Default::default(),
            failed: Default::default(),
            releases: releases.unwrap_or_else(|| Arc::new(crate::release::CurlSource)),
            last_poll: Default::default(),
            deferred: Default::default(),
            installed,
            compare_installed,
        }
    }

    /// Whether the installed binary is newer than this running process: another daemon's
    /// upgrade (or `just install`) replaced it after this one started. The commit isn't
    /// embedded in the binary, so the file's modification time against the daemon's start is the
    /// comparison; an unreadable file is "not newer".
    pub fn installed_is_newer(&self, started_at: DateTime<Utc>) -> bool {
        if !self.compare_installed {
            return false;
        }
        let Ok(path) = self.installed_path() else {
            return false;
        };
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map(|m| DateTime::<Utc>::from(m) > started_at)
            .unwrap_or(false)
    }

    pub fn releases(&self) -> Arc<dyn crate::release::ReleaseSource> {
        self.releases.clone()
    }

    /// Whether GitHub may be asked again, and if so counts this as the ask: at most once per
    /// [`crate::release::POLL_EVERY`], failures included, so errors and rate limits back off too.
    pub fn poll_due(&self) -> bool {
        let mut last = self.last_poll.lock().expect("poll lock");
        if last.is_some_and(|t| t.elapsed() < crate::release::POLL_EVERY) {
            return false;
        }
        *last = Some(std::time::Instant::now());
        true
    }

    /// Claims the single upgrade slot; `false` if one is under way. Release with [`Self::release`].
    pub fn claim(&self) -> bool {
        !self.busy.swap(true, Ordering::SeqCst)
    }

    pub fn release(&self) {
        self.busy.store(false, Ordering::SeqCst);
    }

    pub fn note_failed(&self, sha: &str) {
        *self.failed.lock().expect("failed-sha lock") = Some(sha.to_string());
    }

    /// Remembers `sha` as held back; `true` the first time for that commit.
    pub fn note_deferred(&self, sha: &str) -> bool {
        let mut d = self.deferred.lock().expect("deferred-sha lock");
        let first = d.as_deref() != Some(sha);
        *d = Some(sha.to_string());
        first
    }

    pub fn failed_before(&self, sha: &str) -> bool {
        self.failed.lock().expect("failed-sha lock").as_deref() == Some(sha)
    }

    /// The newest commit on `integration` (first-parent, at most [`LOOKBACK`] back) whose runs
    /// have all finished green. `Ok(None)` when nothing newer than the last upgrade qualifies.
    pub async fn newest_green(
        &self,
        store: &Store,
        repo: &Path,
        integration: &str,
    ) -> Result<Option<String>, String> {
        let log = worktree::run_git(
            repo,
            &[
                "rev-list",
                "--first-parent",
                "-n",
                &LOOKBACK.to_string(),
                &format!("refs/heads/{integration}"),
            ],
        )
        .await
        .map_err(|e| e.to_string())?;
        let built = store.get_meta(BUILT_KEY).await.ok().flatten();
        for sha in log.split_whitespace() {
            if let Some(built) = built.as_deref().filter(|b| !b.is_empty())
                && (built == sha || is_ancestor(repo, sha, built).await)
            {
                return Ok(None);
            }
            let gh = self.gh.clone();
            let s = sha.to_string();
            let runs = tokio::task::spawn_blocking(move || gh.runs(&s))
                .await
                .map_err(|e| e.to_string())??;
            if !runs.is_empty()
                && runs
                    .iter()
                    .all(|r| r.status == "completed" && r.conclusion == "success")
            {
                return Ok(Some(sha.to_string()));
            }
        }
        Ok(None)
    }

    /// Builds `sha` in a throwaway detached worktree (the human's checkout is never touched),
    /// with a target dir of its own kept between upgrades so builds are incremental.
    pub async fn build(&self, ws: &Workspace, sha: &str) -> Result<(), String> {
        let dir = ws.state_dir().join("upgrade-src");
        let _ = worktree::remove(&ws.repo, &dir, true).await;
        let _ = std::fs::remove_dir_all(&dir);
        let _ = worktree::prune(&ws.repo).await;
        let dir_str = dir.to_string_lossy().into_owned();
        worktree::run_git(&ws.repo, &["worktree", "add", "--detach", &dir_str, sha])
            .await
            .map_err(|e| format!("checking out {sha}: {e}"))?;
        // The build replaces the installed binary; keep the running one to roll back to.
        let result = match crate::exe_path()
            .map_err(anyhow::Error::from)
            .and_then(|exe| crate::rollback::stash_previous(ws, &exe))
        {
            Ok(()) => self.run_build(ws, &dir).await,
            Err(e) => Err(format!("keeping the previous binary: {e:#}")),
        };
        let _ = worktree::remove(&ws.repo, &dir, true).await;
        result
    }

    /// The path the installed binary is looked at: the test hook, else the live path.
    fn installed_path(&self) -> std::io::Result<std::path::PathBuf> {
        match &self.installed {
            Some(p) => Ok(p.clone()),
            None => crate::exe_path(),
        }
    }

    /// Makes the rollback marker armable for an upgrade that builds nothing.
    pub fn keep_previous_for_installed(&self, ws: &Workspace) -> Result<(), String> {
        let path = self.installed_path().map_err(|e| e.to_string())?;
        crate::rollback::keep_previous_or(ws, &path).map_err(|e| format!("{e:#}"))
    }

    /// Runs the new binary's self-check. `Err` means the daemon must stay as it is.
    pub async fn check_built(&self, ws: &Workspace) -> Result<(), String> {
        let (program, args): (String, Vec<String>) = match &self.preflight {
            Preflight::Skip => return Ok(()),
            Preflight::Command(c) => {
                let (p, a) = c.split_first().ok_or("empty preflight command")?;
                (p.clone(), a.to_vec())
            }
            Preflight::Real => {
                real_check_command(&crate::exe_path().map_err(|e| e.to_string())?, ws)
            }
        };
        let mut out = None;
        for _ in 0..CHECK_ATTEMPTS {
            let run = tokio::time::timeout(
                self.check_timeout,
                Command::new(&program)
                    .args(&args)
                    .kill_on_drop(true)
                    .output(),
            )
            .await;
            if let Ok(done) = run {
                out = Some(done.map_err(|e| format!("running the new binary {program}: {e}"))?);
                break;
            }
        }
        let out = out.ok_or_else(|| {
            format!(
                "the new binary's self-check timed out ({CHECK_ATTEMPTS} attempts of {} s)",
                self.check_timeout.as_secs()
            )
        })?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = stderr.lines().collect();
        let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
        Err(format!(
            "the new binary's self-check failed ({}):\n{tail}",
            out.status
        ))
    }

    async fn run_build(&self, ws: &Workspace, dir: &Path) -> Result<(), String> {
        let (program, args) = self.build.split_first().ok_or("empty build command")?;
        // The real build installs into a private root, then `signing::install` puts the signed
        // copy over the live binary in one rename: cargo never writes the live path, so it is
        // never linker-signed or unsigned while launchd may start it (ticket 7bs2).
        let root = ws.state_dir().join("upgrade-root");
        let mut child = Command::new(program);
        child.args(args);
        if self.sign {
            child.arg("--root").arg(&root);
        }
        let child = child
            .current_dir(dir)
            .env("CARGO_TARGET_DIR", ws.state_dir().join("upgrade-target"))
            .kill_on_drop(true)
            .output();
        let out = tokio::time::timeout(BUILD_TIMEOUT, child)
            .await
            .map_err(|_| "the build timed out after an hour".to_string())?
            .map_err(|e| format!("running {program}: {e}"))?;
        if out.status.success() {
            if self.sign {
                let exe = crate::exe_path().map_err(|e| format!("finding the binary: {e}"))?;
                // On failure the old binary is untouched, so the upgrade fails cleanly.
                crate::signing::install(&root.join("bin/bridle"), &exe)
                    .map_err(|e| format!("installing the built binary: {e:#}"))?;
            }
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = stderr.lines().collect();
        let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
        Err(format!(
            "{} failed ({}):\n{tail}",
            self.build.join(" "),
            out.status
        ))
    }
}

/// The self-check command: the binary at the live path, which is what launchd execs after the
/// restart (the build is installed there, re-signed, before this runs), not a staged copy.
fn real_check_command(exe: &Path, ws: &Workspace) -> (String, Vec<String>) {
    (
        exe.to_string_lossy().into_owned(),
        vec![
            "serve".into(),
            "--check".into(),
            "--repo".into(),
            ws.repo.to_string_lossy().into_owned(),
            "--workspace".into(),
            ws.workspace.to_string_lossy().into_owned(),
        ],
    )
}

/// Paths the binary is built from. The `include_*!` uses in the crates all sit in tests, so
/// nothing under `workflow/` or `docs/` reaches the binary; if one is added outside tests, add
/// its path here.
fn feeds_binary(path: &str) -> bool {
    path.starts_with("crates/")
        || path.starts_with(".cargo/")
        || matches!(
            path,
            "Cargo.toml" | "Cargo.lock" | "rust-toolchain" | "rust-toolchain.toml"
        )
}

/// The commit the last upgrade built, if any.
pub async fn built(store: &Store) -> Option<String> {
    store
        .get_meta(BUILT_KEY)
        .await
        .ok()
        .flatten()
        .filter(|b| !b.is_empty())
}

/// When the last upgrade was built, from the stored `upgrade.built` events (not memory: the
/// upgrade restarts the daemon). Not `daemon.started`, which any restart emits, a crash
/// included; the interval spaces upgrades. `None` when there has been none.
pub async fn last_built_at(store: &Store) -> Option<DateTime<Utc>> {
    let q = EventQuery {
        kind: Some(event_kind::UPGRADE_BUILT.to_string()),
        limit: Some(1),
        ..Default::default()
    };
    store.list_events(q).await.ok()?.pop().map(|e| e.ts)
}

/// Whether an automatic upgrade may go at `now`: no earlier upgrade, or `min` has passed since it.
pub fn interval_passed(last: Option<DateTime<Utc>>, now: DateTime<Utc>, min: Duration) -> bool {
    match (last, chrono::Duration::from_std(min)) {
        (Some(last), Ok(min)) => now - last >= min,
        _ => true,
    }
}

/// Whether the diff from the last built commit to `sha` changes anything the binary is built
/// from. `true` (build) whenever that can't be told: nothing built yet, or git can't diff.
pub async fn needs_build(store: &Store, repo: &Path, sha: &str) -> bool {
    let Some(built) = built(store).await else {
        return true;
    };
    match worktree::run_git(repo, &["diff", "--name-only", &format!("{built}..{sha}")]).await {
        Ok(out) => out.lines().any(feeds_binary),
        Err(_) => true,
    }
}

/// Records the commit the daemon is about to restart into.
pub async fn record_built(store: &Store, sha: &str) {
    let _ = store.swap_meta(BUILT_KEY, sha).await;
}

async fn is_ancestor(repo: &Path, ancestor: &str, of: &str) -> bool {
    worktree::run_git(repo, &["merge-base", "--is-ancestor", ancestor, of])
        .await
        .is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn bridle_repo_is_told_by_its_crate_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_bridle_repo(dir.path()));
        std::fs::create_dir_all(dir.path().join("crates/bridle")).unwrap();
        assert!(is_bridle_repo(dir.path()));
    }

    use super::*;

    #[test]
    fn github_is_polled_at_most_every_interval() {
        let u = Upgrader::new(
            Arc::new(crate::ci::RealGh::new(".".into())),
            None,
            None,
            None,
            None,
        );
        assert!(u.poll_due());
        assert!(!u.poll_due());
    }

    async fn git(repo: &Path, args: &[&str]) -> String {
        let out = tokio::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(repo)
            .output()
            .await
            .expect("git");
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    async fn commit(repo: &Path, file: &str) -> String {
        let p = repo.join(file);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        std::fs::write(&p, file).expect("write");
        git(repo, &["add", "-A"]).await;
        git(repo, &["commit", "-m", file]).await;
        git(repo, &["rev-parse", "HEAD"]).await
    }

    fn script_upgrader(dir: &Path, body: &str) -> Upgrader {
        let script = dir.join("check.sh");
        std::fs::write(&script, body).expect("write");
        let mut up = Upgrader::new(
            Arc::new(crate::ci::RealGh::new(dir.to_path_buf())),
            None,
            Some(vec!["sh".into(), script.to_string_lossy().into_owned()]),
            None,
            None,
        );
        up.check_timeout = Duration::from_millis(500);
        up
    }

    #[test]
    fn the_real_self_check_runs_the_given_live_binary() {
        let ws = Workspace::new(Path::new("/w"), None);
        let (program, args) = real_check_command(Path::new("/live/bridle"), &ws);
        assert_eq!(program, "/live/bridle");
        assert_eq!(&args[..2], ["serve", "--check"]);
    }

    #[tokio::test]
    async fn a_slow_first_self_check_is_retried() {
        let tmp = tempfile::tempdir().expect("tmp");
        let marker = tmp.path().join("ran");
        let up = script_upgrader(
            tmp.path(),
            &format!(
                "if [ -e {m} ]; then exit 0; fi\ntouch {m}\nsleep 5\n",
                m = marker.display()
            ),
        );
        let ws = Workspace::new(tmp.path(), None);
        assert_eq!(up.check_built(&ws).await, Ok(()));
    }

    #[tokio::test]
    async fn a_self_check_that_always_times_out_is_refused() {
        let tmp = tempfile::tempdir().expect("tmp");
        let up = script_upgrader(tmp.path(), "sleep 5\n");
        let ws = Workspace::new(tmp.path(), None);
        let err = up.check_built(&ws).await.expect_err("refused");
        assert!(err.contains("timed out"), "{err}");
    }

    #[tokio::test]
    async fn a_failing_self_check_is_not_retried() {
        let tmp = tempfile::tempdir().expect("tmp");
        let up = script_upgrader(tmp.path(), "echo boom >&2\nexit 3\n");
        let ws = Workspace::new(tmp.path(), None);
        let err = up.check_built(&ws).await.expect_err("refused");
        assert!(err.contains("boom"), "{err}");
    }

    #[test]
    fn the_interval_blocks_until_it_has_passed() {
        let t0 = Utc::now();
        let min = Duration::from_secs(3 * 3600);
        // Never upgraded: go.
        assert!(interval_passed(None, t0, min));
        assert!(!interval_passed(
            Some(t0),
            t0 + chrono::Duration::hours(2),
            min
        ));
        assert!(interval_passed(
            Some(t0),
            t0 + chrono::Duration::hours(3),
            min
        ));
        // Zero restores the old behaviour.
        assert!(interval_passed(Some(t0), t0, Duration::ZERO));
    }

    #[tokio::test]
    async fn the_last_upgrade_time_comes_from_the_stored_events() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let db = tmp.path().join("bridle.db");
        let store = Store::open(&db).await.expect("store");
        assert!(last_built_at(&store).await.is_none());
        store
            .append_event(
                event_kind::DAEMON_STARTED,
                "system".into(),
                None,
                serde_json::json!({}),
            )
            .await
            .expect("event");
        assert!(last_built_at(&store).await.is_none());
        let ev = store
            .append_event(
                event_kind::UPGRADE_BUILT,
                "system".into(),
                None,
                serde_json::json!({}),
            )
            .await
            .expect("event");
        // A fresh handle on the same file, as after a restart.
        drop(store);
        let store = Store::open(&db).await.expect("reopen");
        // The store keeps milliseconds.
        let at = last_built_at(&store).await.expect("stored");
        assert!((at - ev.ts).num_milliseconds().abs() <= 1);
    }

    #[tokio::test]
    async fn only_files_the_binary_is_built_from_need_a_build() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(&repo).expect("mkdir");
        git(&repo, &["init", "-q"]).await;
        let store = Store::open(tmp.path().join("bridle.db"))
            .await
            .expect("store");
        let base = commit(&repo, "crates/a/src/lib.rs").await;
        // Nothing built yet: build.
        assert!(needs_build(&store, &repo, &base).await);
        record_built(&store, &base).await;

        let docs = commit(&repo, "docs/tickets/open/x.md").await;
        let flow = commit(&repo, "workflow/base/rules/x.md").await;
        assert!(!needs_build(&store, &repo, &docs).await);
        assert!(!needs_build(&store, &repo, &flow).await);

        for (i, file) in ["crates/a/src/main.rs", "Cargo.lock", "Cargo.toml"]
            .into_iter()
            .enumerate()
        {
            let sha = commit(&repo, file).await;
            assert!(needs_build(&store, &repo, &sha).await, "{file} (#{i})");
            // A mixed range still builds: the docs commit before it doesn't hide it.
            record_built(&store, &docs).await;
            assert!(needs_build(&store, &repo, &sha).await);
            record_built(&store, &base).await;
        }
    }
}
