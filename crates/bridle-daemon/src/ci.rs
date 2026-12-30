//! CI watcher: every tick lists the integration branch's recent GitHub Actions
//! runs (through `gh`), and for each commit whose runs have all finished emits
//! one `ci.completed` and tells the manager if it failed. A run that failed
//! only because GitHub never gave a job a runner is re-run first (yuf7). Opt-in
//! with `[ci] github = true`; off, `tick` does nothing (tickets c8qw, ysmu).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bridle_api::types::{CiStatus, MessageKind, When, event_kind};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;

use crate::events::Emitter;
use crate::store::Store;
use crate::supervisor::{AgentManager, ToTarget};

/// One tick per minute; the counts below are in ticks, so the cadence is
/// deterministic to test.
pub const TICK_INTERVAL: Duration = Duration::from_secs(60);
/// How many recent runs of the branch to look at: enough to cover every push
/// between two ticks, and a long outage, without a huge reply.
const RUN_LIMIT: u32 = 50;
/// How often the watcher re-runs a run's jobs that got no runner.
const MAX_RERUNS: u32 = 2;
/// GitHub's annotation on a job it cancelled for lack of a hosted runner.
const NO_RUNNER: &str = "was not acquired by Runner";
const RUN_FIELDS: &str = "databaseId,status,conclusion,url,headSha,attempt,updatedAt";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub database_id: u64,
    pub status: String,
    #[serde(default)]
    pub conclusion: String,
    #[serde(default)]
    pub url: String,
    /// The commit the run is for.
    #[serde(default)]
    pub head_sha: String,
    /// 1 for the first try; each re-run keeps the run id and adds one.
    #[serde(default)]
    pub attempt: u32,
    /// When the run last changed: its finish time once completed.
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
}

/// How many failing test names a report lists.
const MAX_TESTS: usize = 5;

/// A job of a run that did not succeed.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub conclusion: String,
    /// Whether any step ran; a job that never got a runner has none.
    pub ran_steps: bool,
    /// The step that failed (or was cut off).
    pub failed_step: Option<String>,
    /// Messages of the job's failure annotations.
    pub annotations: Vec<String>,
    /// The tests nextest reported as failed, from the job's log.
    pub failed_tests: Vec<String>,
    /// The log's first panic (or failed assert): where, and its message.
    pub panic: Option<String>,
}

/// The failing tests and first panic in a job's log, as `gh run view
/// --log-failed` prints it: `job\tstep\ttimestamp text`, coloured.
fn parse_log(log: &str) -> (Vec<String>, Option<String>) {
    let lines: Vec<String> = log
        .lines()
        .map(|l| {
            let l = strip_ansi(l.splitn(3, '\t').last().unwrap_or(l));
            match l.split_once(' ') {
                Some((time, text)) if time.ends_with('Z') && time.contains('T') => text.to_string(),
                _ => l,
            }
        })
        .collect();
    let mut tests: Vec<String> = Vec::new();
    for line in &lines {
        // "FAIL [ 0.04s] ( 12/2014) crate module::test"; nextest repeats it in its summary.
        let Some((status, rest)) = line.trim_start().split_once(" [") else {
            continue;
        };
        let status = status.rsplit(' ').next().unwrap_or("");
        if !(matches!(status, "FAIL" | "TIMEOUT") || status.starts_with("SIG")) {
            continue;
        }
        let Some((_, name)) = rest.split_once(']') else {
            continue;
        };
        let name = name.trim_start();
        let name = match name.strip_prefix('(').and_then(|n| n.split_once(')')) {
            Some((_, after)) => after,
            None => name,
        };
        let name = name.trim().to_string();
        if !tests.contains(&name) {
            tests.push(name);
        }
    }
    let panic = lines
        .iter()
        .position(|l| l.contains("panicked at "))
        .map(|i| {
            let message = lines.get(i + 1).map_or("", |l| l.trim());
            let message = if message.starts_with("note:") {
                ""
            } else {
                message
            };
            format!("{} {message}", lines[i].trim())
                .trim()
                .chars()
                .take(300)
                .collect()
        });
    (tests, panic)
}

/// Drops terminal colour sequences (`ESC [ ... letter`).
fn strip_ansi(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            chars.find(|c| c.is_ascii_alphabetic());
        } else if c != '\u{feff}' {
            out.push(c);
        }
    }
    out
}

impl Job {
    fn got_no_runner(&self) -> bool {
        self.conclusion == "cancelled"
            && !self.ran_steps
            && self.annotations.iter().any(|a| a.contains(NO_RUNNER))
    }

    fn describe(&self) -> String {
        let mut s = format!("{} {}", self.name, self.conclusion);
        match &self.failed_step {
            Some(step) => s.push_str(&format!(" at step '{step}'")),
            None if !self.ran_steps => s.push_str(", no steps run"),
            None => {}
        }
        if !self.annotations.is_empty() {
            let notes: Vec<String> = self
                .annotations
                .iter()
                .take(3)
                .map(|a| a.lines().next().unwrap_or("").chars().take(200).collect())
                .collect();
            s.push_str(&format!(" ({})", notes.join(" | ")));
        }
        if !self.failed_tests.is_empty() {
            let shown = self.failed_tests.len().min(MAX_TESTS);
            s.push_str(&format!(
                ", failed tests: {}",
                self.failed_tests[..shown].join(", ")
            ));
            if self.failed_tests.len() > shown {
                s.push_str(&format!(" +{} more", self.failed_tests.len() - shown));
            }
        }
        if let Some(panic) = &self.panic {
            s.push_str(&format!(", first panic: {panic}"));
        }
        s
    }
}

/// The non-success jobs in `gh run view --json jobs` output. A job's id is
/// also its check run's, for the annotations.
fn parse_jobs(out: &str) -> Result<Vec<Job>, String> {
    #[derive(Deserialize)]
    struct Jobs {
        jobs: Vec<RawJob>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RawJob {
        database_id: u64,
        name: String,
        #[serde(default)]
        conclusion: String,
        #[serde(default)]
        steps: Vec<Step>,
    }
    #[derive(Deserialize)]
    struct Step {
        name: String,
        #[serde(default)]
        conclusion: String,
    }
    let jobs: Jobs = serde_json::from_str(out).map_err(|e| format!("parsing gh run view: {e}"))?;
    Ok(jobs
        .jobs
        .into_iter()
        .filter(|j| !matches!(j.conclusion.as_str(), "success" | "skipped" | "neutral"))
        .map(|j| {
            let step_with = |c: &str| j.steps.iter().find(|s| s.conclusion == c);
            let failed_step = step_with("failure")
                .or_else(|| step_with("timed_out"))
                .or_else(|| step_with("cancelled"))
                .map(|s| s.name.clone());
            Job {
                id: j.database_id,
                ran_steps: j.steps.iter().any(|s| s.conclusion != "skipped"),
                failed_step,
                name: j.name,
                conclusion: j.conclusion,
                annotations: Vec::new(),
                failed_tests: Vec::new(),
                panic: None,
            }
        })
        .collect())
}

/// The messages of the failure-level annotations in the check-run API's reply.
fn parse_annotations(out: &str) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Annotation {
        #[serde(default)]
        annotation_level: String,
        #[serde(default)]
        message: String,
    }
    let all: Vec<Annotation> =
        serde_json::from_str(out).map_err(|e| format!("parsing annotations: {e}"))?;
    Ok(all
        .into_iter()
        .filter(|a| a.annotation_level == "failure")
        .map(|a| a.message)
        .collect())
}

/// The external tool the watcher shells out to, behind a trait so tests
/// inject canned output. Blocking; the watcher calls it from `spawn_blocking`.
pub trait Gh: Send + Sync + 'static {
    /// The recent runs of `branch`, newest first, each tagged with its commit.
    fn branch_runs(&self, branch: &str) -> Result<Vec<Run>, String>;
    /// The runs of one commit (the upgrade check asks for its CI result).
    fn runs(&self, sha: &str) -> Result<Vec<Run>, String>;
    /// The jobs of one run that did not succeed.
    fn failed_jobs(&self, run_id: u64) -> Result<Vec<Job>, String>;
    /// The log of one job's failed steps. Defaulted: only the watcher's own tests need one.
    fn job_log(&self, _job_id: u64) -> Result<String, String> {
        Err("no job log".to_string())
    }
    /// Starts another attempt of one run's non-success jobs.
    fn rerun_failed(&self, run_id: u64) -> Result<(), String>;
}

pub struct RealGh {
    cwd: PathBuf,
}

impl RealGh {
    pub fn new(cwd: PathBuf) -> Self {
        RealGh { cwd }
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
        let out = Command::new(program)
            .args(args)
            .current_dir(&self.cwd)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|e| format!("running {program}: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "{program} {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

impl Gh for RealGh {
    fn branch_runs(&self, branch: &str) -> Result<Vec<Run>, String> {
        let out = self.run(
            "gh",
            &[
                "run",
                "list",
                "--branch",
                branch,
                "--limit",
                &RUN_LIMIT.to_string(),
                "--json",
                RUN_FIELDS,
            ],
        )?;
        serde_json::from_str(&out).map_err(|e| format!("parsing gh run list: {e}"))
    }

    fn runs(&self, sha: &str) -> Result<Vec<Run>, String> {
        let out = self.run(
            "gh",
            &["run", "list", "--commit", sha, "--json", RUN_FIELDS],
        )?;
        serde_json::from_str(&out).map_err(|e| format!("parsing gh run list: {e}"))
    }

    fn failed_jobs(&self, run_id: u64) -> Result<Vec<Job>, String> {
        let out = self.run(
            "gh",
            &["run", "view", &run_id.to_string(), "--json", "jobs"],
        )?;
        Ok(parse_jobs(&out)?
            .into_iter()
            .map(|mut job| {
                let id = job.id;
                // gh fills {owner}/{repo} from the clone it runs in.
                let path = format!("repos/{{owner}}/{{repo}}/check-runs/{id}/annotations");
                // The job and step are still worth reporting without them.
                match self
                    .run("gh", &["api", &path])
                    .and_then(|o| parse_annotations(&o))
                {
                    Ok(notes) => job.annotations = notes,
                    Err(e) => tracing::warn!(error = %e, "CI watch: no annotations"),
                }
                job
            })
            .collect())
    }

    fn job_log(&self, job_id: u64) -> Result<String, String> {
        // `gh api .../logs` refuses the log's colour codes; this doesn't.
        self.run(
            "gh",
            &["run", "view", "--job", &job_id.to_string(), "--log-failed"],
        )
    }

    fn rerun_failed(&self, run_id: u64) -> Result<(), String> {
        self.run("gh", &["run", "rerun", &run_id.to_string(), "--failed"])
            .map(|_| ())
    }
}

fn is_failed(run: &Run) -> bool {
    matches!(
        run.conclusion.as_str(),
        "failure" | "timed_out" | "startup_failure"
    )
}

/// The result of a commit's finished runs.
fn conclude(runs: &[Run]) -> &'static str {
    if runs.iter().any(is_failed) {
        "failure"
    } else if runs.iter().any(|r| r.conclusion == "cancelled") {
        "cancelled"
    } else {
        "success"
    }
}

/// Where a commit comes in push order: the id of its first run. Run ids only
/// grow and a re-run keeps its id, so finish and re-run times don't matter.
fn pushed_order(runs: &[Run]) -> u64 {
    runs.iter().map(|r| r.database_id).min().unwrap_or(0)
}

#[derive(Default)]
struct State {
    /// Commits already reported (or, on the first look, already history), with
    /// the conclusion reported (`None` for history). A re-run keeps the run id
    /// and replaces its result, so a changed conclusion is reported again.
    seen: HashMap<String, Option<&'static str>>,
    /// `(run id, attempt)` already re-run: the list can still show the old
    /// attempt on the next tick.
    rerun: HashSet<(u64, u32)>,
    /// The first successful look has happened.
    started: bool,
    /// The newest [`pushed_order`] of the first look (`None` if it saw no runs).
    /// A later unseen commit below it is history: `gh` can list older runs
    /// than usual, and run ids only grow, so a real new push is above it.
    floor: Option<u64>,
    /// A `gh` failure was already logged; cleared by the next success,
    /// so an outage is one warning, not one per tick.
    warned: bool,
}

struct Inner {
    enabled: bool,
    branch: String,
    gh: Arc<dyn Gh>,
    store: Store,
    manager: AgentManager,
    emitter: Emitter,
    state: tokio::sync::Mutex<State>,
    /// The status and its commit's [`pushed_order`].
    last: Mutex<Option<(u64, CiStatus)>>,
}

#[derive(Clone)]
pub struct CiWatcher(Arc<Inner>);

impl CiWatcher {
    pub fn new(
        enabled: bool,
        branch: String,
        gh: Arc<dyn Gh>,
        store: Store,
        manager: AgentManager,
        emitter: Emitter,
    ) -> Self {
        CiWatcher(Arc::new(Inner {
            enabled,
            branch,
            gh,
            store,
            manager,
            emitter,
            state: tokio::sync::Mutex::new(State::default()),
            last: Mutex::new(None),
        }))
    }

    pub fn enabled(&self) -> bool {
        self.0.enabled
    }

    /// The result of the newest commit that has finished, for `bridle status`.
    pub fn last(&self) -> Option<CiStatus> {
        let last = self.0.last.lock().expect("ci last lock");
        last.as_ref().map(|(_, status)| status.clone())
    }

    pub async fn tick(&self) {
        if !self.0.enabled {
            return;
        }
        let mut st = self.0.state.lock().await;
        let branch = self.0.branch.clone();
        let Some(runs) = self.call(&mut st, move |gh| gh.branch_runs(&branch)).await else {
            return;
        };
        // Group by commit, newest push first. A commit with no runs yet is not
        // in the list; it shows up on a later tick.
        let mut commits: Vec<(String, Vec<Run>)> = Vec::new();
        for run in runs {
            match commits.iter_mut().find(|(sha, _)| *sha == run.head_sha) {
                Some((_, group)) => group.push(run),
                None => commits.push((run.head_sha.clone(), vec![run])),
            }
        }
        commits.sort_by_key(|(_, group)| std::cmp::Reverse(pushed_order(group)));
        if !st.started {
            // Only the newest commit is news on the first look (a restart or
            // a new project); the rest is history.
            st.started = true;
            st.floor = commits.first().map(|(_, group)| pushed_order(group));
            st.seen
                .extend(commits.iter().skip(1).map(|(sha, _)| (sha.clone(), None)));
        }
        // Oldest first, so events and wakes arrive in push order.
        for (sha, group) in commits.into_iter().rev() {
            if !group.iter().all(|r| r.status == "completed") {
                continue;
            }
            // An unseen commit older than the first look's newest was never news
            // (br-h2mh): a stale list must not replay it.
            if !st.seen.contains_key(&sha) && st.floor.is_some_and(|f| pushed_order(&group) < f) {
                st.seen.insert(sha.clone(), None);
            }
            let conclusion = conclude(&group);
            match st.seen.get(&sha) {
                // History from the first look is never announced, but it answers
                // `bridle ci` while newer runs are still going (br-tksz).
                Some(None) => {
                    self.remember(&sha, &group, None);
                    continue;
                }
                Some(Some(prev)) if *prev == conclusion => continue,
                _ => {}
            }
            let mut failures = None;
            if conclusion == "failure" {
                let failed: Vec<&Run> = group.iter().filter(|r| is_failed(r)).collect();
                if failed
                    .iter()
                    .all(|r| st.rerun.contains(&(r.database_id, r.attempt)))
                {
                    continue;
                }
                match self.rerun_or_describe(&mut st, &failed).await {
                    Some(text) => failures = Some(text),
                    // Re-running: nothing to report until it finishes.
                    None => continue,
                }
            }
            st.seen.insert(sha.clone(), Some(conclusion));
            self.finish(&sha, group, failures).await;
        }
    }

    /// For a commit's failed runs: re-runs them and returns `None` if they
    /// failed only for lack of a runner and have re-runs left; otherwise says
    /// what failed.
    async fn rerun_or_describe(&self, st: &mut State, failed: &[&Run]) -> Option<String> {
        let mut parts = Vec::new();
        let mut no_runner = true;
        for run in failed {
            let id = run.database_id;
            match self.blocking(move |gh| gh.failed_jobs(id)).await {
                Ok(mut jobs) => {
                    for job in jobs.iter_mut().filter(|j| j.conclusion == "failure") {
                        let job_id = job.id;
                        match self.blocking(move |gh| gh.job_log(job_id)).await {
                            Ok(log) => (job.failed_tests, job.panic) = parse_log(&log),
                            Err(e) => {
                                tracing::warn!(job = job_id, error = %e, "CI watch: no job log")
                            }
                        }
                    }
                    no_runner &= !jobs.is_empty() && jobs.iter().all(Job::got_no_runner);
                    if jobs.is_empty() {
                        parts.push(format!("run {id} {}, no failed job", run.conclusion));
                    }
                    parts.extend(jobs.iter().map(Job::describe));
                }
                Err(e) => {
                    tracing::warn!(run = id, error = %e, "CI watch: couldn't list failed jobs");
                    no_runner = false;
                    parts.push(format!("(job details unavailable: {e})"));
                }
            }
        }
        if no_runner && failed.iter().all(|r| r.attempt <= MAX_RERUNS) {
            let mut errors = Vec::new();
            for run in failed {
                let id = run.database_id;
                match self.blocking(move |gh| gh.rerun_failed(id)).await {
                    Ok(()) => {
                        tracing::info!(
                            run = id,
                            attempt = run.attempt,
                            "CI watch: no runner; re-running"
                        );
                        st.rerun.insert((id, run.attempt));
                    }
                    Err(e) => errors.push(e),
                }
            }
            if errors.is_empty() {
                return None;
            }
            parts.push(format!("automatic re-run failed: {}", errors.join("; ")));
        }
        let attempt = failed.iter().map(|r| r.attempt).max().unwrap_or(1);
        if attempt > 1 {
            parts.push(format!("attempt {attempt}"));
        }
        Some(parts.join("; "))
    }

    async fn blocking<T: Send + 'static>(
        &self,
        f: impl FnOnce(&dyn Gh) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let gh = self.0.gh.clone();
        tokio::task::spawn_blocking(move || f(gh.as_ref()))
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
    }

    /// Runs one blocking `gh`/`git` call; a failure is logged once until the
    /// next success and yields `None`.
    async fn call<T: Send + 'static>(
        &self,
        st: &mut State,
        f: impl FnOnce(&dyn Gh) -> Result<T, String> + Send + 'static,
    ) -> Option<T> {
        match self.blocking(f).await {
            Ok(v) => {
                st.warned = false;
                Some(v)
            }
            Err(e) => {
                if !st.warned {
                    tracing::warn!(error = %e, "CI watch: gh failed; retrying next tick");
                    st.warned = true;
                }
                None
            }
        }
    }

    /// Makes a finished commit's result the status, unless a newer commit's is
    /// held: an older one can finish, or pass a re-run, after a newer one.
    fn remember(
        &self,
        sha: &str,
        runs: &[Run],
        failures: Option<&str>,
    ) -> (&'static str, Option<String>) {
        let conclusion = conclude(runs);
        let url = runs
            .iter()
            .find(|r| is_failed(r))
            .or(runs.first())
            .map(|r| r.url.clone());
        let order = pushed_order(runs);
        let mut last = self.0.last.lock().expect("ci last lock");
        if last.as_ref().is_none_or(|(newest, _)| order >= *newest) {
            let status = CiStatus {
                sha: sha.to_string(),
                conclusion: conclusion.to_string(),
                url: url.clone(),
                failures: failures.map(str::to_string),
                completed_at: runs
                    .iter()
                    .filter_map(|r| r.updated_at)
                    .max()
                    .unwrap_or_else(Utc::now),
            };
            *last = Some((order, status));
        }
        (conclusion, url)
    }

    async fn finish(&self, sha: &str, runs: Vec<Run>, failures: Option<String>) {
        let (conclusion, url) = self.remember(sha, &runs, failures.as_deref());
        let _ = self
            .0
            .emitter
            .emit(
                event_kind::CI_COMPLETED,
                "system".to_string(),
                None,
                json!({"sha": sha, "conclusion": conclusion, "url": url, "failures": failures}),
            )
            .await;
        let Some(failures) = failures else {
            return;
        };
        let body = format!(
            "CI failed on {sha}: {failures}; {}. Don't merge until it's green.",
            url.as_deref().unwrap_or("no url"),
        );
        self.notify_manager(body).await;
    }

    /// To the first running manager; the human if there is none.
    async fn notify_manager(&self, body: String) {
        let manager = match self.0.store.list_agents(false).await {
            Ok(agents) => agents
                .into_iter()
                .find(|a| a.role == "manager" && a.state.is_running()),
            Err(_) => None,
        };
        let to = match manager {
            Some(a) => ToTarget::Agent(a.id),
            None => ToTarget::Human,
        };
        let _ = self
            .0
            .manager
            .send(
                "system".to_string(),
                to,
                MessageKind::Note,
                body,
                When::Now,
                None,
            )
            .await;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::config::Config;
    use crate::paths::Workspace;
    use crate::store::{ListMessages, NewAgent};

    /// Scripted `gh`: each call pops the next canned answer (the last one
    /// repeats) and is counted.
    #[derive(Default)]
    struct FakeGh {
        runs: Mutex<VecDeque<Result<Vec<Run>, String>>>,
        calls: Mutex<u32>,
        /// What `failed_jobs` answers; empty means two plain failures.
        jobs: Vec<Job>,
        reruns: Mutex<Vec<u64>>,
        /// What `job_log` answers for every job.
        log: &'static str,
    }

    fn pop<T: Clone>(q: &Mutex<VecDeque<T>>) -> T {
        let mut q = q.lock().unwrap();
        if q.len() > 1 {
            q.pop_front().unwrap()
        } else {
            q.front().expect("scripted answer").clone()
        }
    }

    impl Gh for FakeGh {
        fn branch_runs(&self, _: &str) -> Result<Vec<Run>, String> {
            *self.calls.lock().unwrap() += 1;
            pop(&self.runs)
        }
        fn runs(&self, _: &str) -> Result<Vec<Run>, String> {
            unreachable!("the watcher lists by branch")
        }
        fn failed_jobs(&self, _: u64) -> Result<Vec<Job>, String> {
            if self.jobs.is_empty() {
                return Ok(vec![
                    real_failure("test (ubuntu-latest)"),
                    real_failure("lint"),
                ]);
            }
            Ok(self.jobs.clone())
        }
        fn job_log(&self, _: u64) -> Result<String, String> {
            Ok(self.log.to_string())
        }
        fn rerun_failed(&self, id: u64) -> Result<(), String> {
            self.reruns.lock().unwrap().push(id);
            Ok(())
        }
    }

    fn real_failure(name: &str) -> Job {
        Job {
            id: 1,
            failed_tests: Vec::new(),
            panic: None,
            name: name.to_string(),
            conclusion: "failure".to_string(),
            ran_steps: true,
            failed_step: Some("Run just test".to_string()),
            annotations: vec!["Process completed with exit code 101.".to_string()],
        }
    }

    fn no_runner_job() -> Job {
        Job {
            id: 2,
            failed_tests: Vec::new(),
            panic: None,
            name: "check (macos-latest)".to_string(),
            conclusion: "cancelled".to_string(),
            ran_steps: false,
            failed_step: None,
            annotations: vec![
                "The job was not acquired by Runner of type hosted even after multiple attempts"
                    .to_string(),
            ],
        }
    }

    fn attempt(n: u32, status: &str, conclusion: &str) -> Result<Vec<Run>, String> {
        let mut r = run(status, conclusion);
        r.attempt = n;
        Ok(vec![r])
    }

    fn run_for(sha: &str, id: u64, status: &str, conclusion: &str) -> Run {
        Run {
            database_id: id,
            status: status.to_string(),
            conclusion: conclusion.to_string(),
            url: format!("https://gh/run/{id}"),
            head_sha: sha.to_string(),
            attempt: 1,
            updated_at: None,
        }
    }

    fn run(status: &str, conclusion: &str) -> Run {
        run_for("abc", 7, status, conclusion)
    }

    struct Fixture {
        watcher: CiWatcher,
        gh: Arc<FakeGh>,
        store: Store,
        _dir: tempfile::TempDir,
    }

    async fn fixture(enabled: bool, gh: FakeGh) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("bridle.db")).await.unwrap();
        let emitter = Emitter::new(store.clone());
        let manager = AgentManager::new(
            store.clone(),
            Workspace::new(dir.path().join("repo"), None),
            Config::default(),
            "claude".to_string(),
            "http://127.0.0.1:0".to_string(),
            "test".to_string(),
            emitter.clone(),
            Default::default(),
        );
        let gh = Arc::new(gh);
        let watcher = CiWatcher::new(
            enabled,
            "main".to_string(),
            gh.clone(),
            store.clone(),
            manager,
            emitter,
        );
        Fixture {
            watcher,
            gh,
            store,
            _dir: dir,
        }
    }

    fn script(runs: Vec<Result<Vec<Run>, String>>) -> FakeGh {
        FakeGh {
            runs: Mutex::new(runs.into()),
            ..Default::default()
        }
    }

    async fn ci_events(store: &Store) -> Vec<bridle_api::types::Event> {
        store
            .list_events(bridle_api::types::EventQuery {
                kind: Some("ci.".to_string()),
                ..Default::default()
            })
            .await
            .unwrap()
    }

    async fn human_messages(store: &Store) -> Vec<String> {
        store
            .list_messages(ListMessages {
                to: Some("human".to_string()),
                ..Default::default()
            })
            .await
            .unwrap()
            .into_iter()
            .map(|m| m.body)
            .collect()
    }

    #[tokio::test]
    async fn disabled_makes_no_calls() {
        let f = fixture(false, script(vec![Ok(vec![])])).await;
        for _ in 0..5 {
            f.watcher.tick().await;
        }
        assert_eq!(*f.gh.calls.lock().unwrap(), 0);
        assert!(f.watcher.last().is_none());
    }

    #[tokio::test]
    async fn success_emits_event_and_sends_nothing() {
        let f = fixture(true, script(vec![Ok(vec![run("completed", "success")])])).await;
        f.watcher.tick().await;
        let last = f.watcher.last().unwrap();
        assert_eq!(
            (last.sha.as_str(), last.conclusion.as_str()),
            ("abc", "success")
        );
        assert_eq!(ci_events(&f.store).await.len(), 1);
        assert!(human_messages(&f.store).await.is_empty());
    }

    #[tokio::test]
    async fn rerun_that_passes_replaces_the_failure() {
        // Same run id: attempt 1 failed, attempt 2 passed.
        let f = fixture(
            true,
            script(vec![
                Ok(vec![run("completed", "failure")]),
                Ok(vec![run("completed", "success")]),
                Ok(vec![run("completed", "success")]),
            ]),
        )
        .await;
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "failure");
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "success");
        // Unchanged afterwards: no further event.
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 2);
    }

    #[tokio::test]
    async fn failure_messages_the_manager_with_failed_jobs() {
        let f = fixture(true, script(vec![Ok(vec![run("completed", "failure")])])).await;
        let manager = f
            .store
            .insert_agent(NewAgent {
                name: "mgr".to_string(),
                role: "manager".to_string(),
                model: "sonnet".to_string(),
                session_id: "s".to_string(),
                workdir_kind: "repo".to_string(),
                cwd: "/".to_string(),
                worktree: None,
                branch: None,
                created_by: "human".to_string(),
                extra_allowed_tools: vec![],
                extra_env: vec![],
                components: vec![],
            })
            .await
            .unwrap();
        f.store
            .set_agent_state(&manager.id, bridle_api::types::AgentState::Idle)
            .await
            .unwrap();
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "failure");
        let msgs = f
            .store
            .list_messages(ListMessages {
                to: Some(manager.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].body.contains("CI failed on abc"));
        assert!(msgs[0].body.contains(
            "test (ubuntu-latest) failure at step 'Run just test' \
             (Process completed with exit code 101.); lint failure"
        ));
        assert!(msgs[0].body.contains("https://gh/run/7"));
    }

    #[tokio::test]
    async fn failure_without_a_manager_goes_to_the_human() {
        let f = fixture(true, script(vec![Ok(vec![run("completed", "failure")])])).await;
        f.watcher.tick().await;
        assert_eq!(human_messages(&f.store).await.len(), 1);
    }

    #[tokio::test]
    async fn waits_through_no_runs_and_in_progress() {
        let f = fixture(
            true,
            script(vec![
                Ok(vec![]),
                Ok(vec![run("in_progress", "")]),
                Ok(vec![run("completed", "success")]),
            ]),
        )
        .await;
        f.watcher.tick().await;
        f.watcher.tick().await;
        assert!(f.watcher.last().is_none());
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "success");
    }

    #[tokio::test]
    async fn every_run_between_polls_is_recorded_and_first_failure_wakes() {
        // First look: c0 is the newest and already green. Then three pushes
        // land before the next tick: c1 red, c2 red, c3 still running.
        let f = fixture(
            true,
            script(vec![
                Ok(vec![run_for("c0", 1, "completed", "success")]),
                Ok(vec![
                    run_for("c3", 4, "in_progress", ""),
                    run_for("c2", 3, "completed", "failure"),
                    run_for("c1", 2, "completed", "failure"),
                    run_for("c0", 1, "completed", "success"),
                ]),
                Ok(vec![
                    run_for("c3", 4, "completed", "success"),
                    run_for("c2", 3, "completed", "failure"),
                    run_for("c1", 2, "completed", "failure"),
                    run_for("c0", 1, "completed", "success"),
                ]),
            ]),
        )
        .await;
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 1);
        f.watcher.tick().await;
        let events = ci_events(&f.store).await;
        assert_eq!(events.len(), 3);
        assert_eq!(human_messages(&f.store).await.len(), 2);
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 4);
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 4);
        assert_eq!(f.watcher.last().unwrap().sha, "c3");
    }

    #[tokio::test]
    async fn an_older_commit_never_replaces_a_newer_result() {
        let new = |status, conclusion| run_for("new", 2, status, conclusion);
        let old = |status, conclusion| run_for("old", 1, status, conclusion);
        let f = fixture(
            true,
            script(vec![
                // An empty first look, so that "old" is not taken for history.
                Ok(vec![]),
                Ok(vec![new("completed", "failure"), old("in_progress", "")]),
                Ok(vec![
                    new("completed", "failure"),
                    old("completed", "success"),
                ]),
                Ok(vec![
                    new("completed", "success"),
                    old("completed", "success"),
                ]),
            ]),
        )
        .await;
        let status = || {
            let last = f.watcher.last().unwrap();
            (last.sha, last.conclusion)
        };
        let red = ("new".to_string(), "failure".to_string());
        f.watcher.tick().await;
        f.watcher.tick().await;
        assert_eq!(status(), red);
        f.watcher.tick().await;
        assert_eq!(status(), red);
        // Still reported, just not as the status.
        assert_eq!(ci_events(&f.store).await.len(), 2);
        f.watcher.tick().await;
        assert_eq!(status(), ("new".to_string(), "success".to_string()));
    }

    #[tokio::test]
    async fn push_order_is_the_first_run_not_the_latest() {
        // A second workflow for the old commit started after the new push, so
        // gh lists the old commit first.
        let f = fixture(
            true,
            script(vec![Ok(vec![
                run_for("old", 3, "completed", "success"),
                run_for("new", 2, "completed", "failure"),
                run_for("old", 1, "completed", "success"),
            ])]),
        )
        .await;
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().sha, "new");
        assert_eq!(ci_events(&f.store).await.len(), 1);
    }

    #[tokio::test]
    async fn an_older_list_never_replays_history_after_the_first_look() {
        // br-h2mh: the first look sees runs 10 and 11; a later list, which
        // `gh` sometimes returns with older runs, adds two failed runs, 1 and 2.
        let f = fixture(
            true,
            script(vec![
                Ok(vec![
                    run_for("c11", 11, "completed", "success"),
                    run_for("c10", 10, "completed", "success"),
                ]),
                Ok(vec![
                    run_for("c11", 11, "completed", "success"),
                    run_for("c10", 10, "completed", "success"),
                    run_for("c1", 2, "completed", "failure"),
                    run_for("c0", 1, "completed", "failure"),
                ]),
            ]),
        )
        .await;
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 1);
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 1);
        assert!(human_messages(&f.store).await.is_empty());
        assert_eq!(f.watcher.last().unwrap().sha, "c11");
    }

    #[tokio::test]
    async fn old_history_is_not_replayed_on_the_first_look() {
        let f = fixture(
            true,
            script(vec![Ok(vec![
                run_for("c1", 2, "completed", "failure"),
                run_for("c0", 1, "completed", "failure"),
            ])]),
        )
        .await;
        f.watcher.tick().await;
        assert_eq!(ci_events(&f.store).await.len(), 1);
    }

    #[tokio::test]
    async fn history_answers_while_the_newest_run_is_going() {
        let finished = Utc::now() - chrono::Duration::hours(1);
        let mut old = run_for("old", 1, "completed", "failure");
        old.updated_at = Some(finished);
        let f = fixture(
            true,
            script(vec![Ok(vec![run_for("new", 2, "in_progress", ""), old])]),
        )
        .await;
        f.watcher.tick().await;
        f.watcher.tick().await;
        let last = f.watcher.last().unwrap();
        assert_eq!(
            (last.sha.as_str(), last.conclusion.as_str()),
            ("old", "failure")
        );
        assert_eq!(last.completed_at, finished);
        assert!(ci_events(&f.store).await.is_empty());
        assert!(human_messages(&f.store).await.is_empty());
    }

    #[tokio::test]
    async fn gh_error_keeps_going_next_tick() {
        let f = fixture(
            true,
            script(vec![
                Err("gh: not found".to_string()),
                Err("gh: not found".to_string()),
                Ok(vec![run("completed", "success")]),
            ]),
        )
        .await;
        f.watcher.tick().await;
        assert!(f.watcher.0.state.lock().await.warned);
        f.watcher.tick().await;
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "success");
        assert!(!f.watcher.0.state.lock().await.warned);
    }

    #[tokio::test]
    async fn a_finished_commit_is_reported_once() {
        let f = fixture(true, script(vec![Ok(vec![run("completed", "success")])])).await;
        for _ in 0..5 {
            f.watcher.tick().await;
        }
        assert_eq!(ci_events(&f.store).await.len(), 1);
    }

    #[tokio::test]
    async fn no_runner_is_rerun_without_a_report() {
        let mut gh = script(vec![
            attempt(1, "completed", "failure"),
            // The list can lag behind the re-run: not asked for twice.
            attempt(1, "completed", "failure"),
            attempt(2, "in_progress", ""),
            attempt(2, "completed", "success"),
        ]);
        gh.jobs = vec![no_runner_job()];
        let f = fixture(true, gh).await;
        for _ in 0..3 {
            f.watcher.tick().await;
        }
        assert_eq!(*f.gh.reruns.lock().unwrap(), [7]);
        assert!(f.watcher.last().is_none());
        assert!(ci_events(&f.store).await.is_empty());
        f.watcher.tick().await;
        assert_eq!(f.watcher.last().unwrap().conclusion, "success");
        assert!(human_messages(&f.store).await.is_empty());
    }

    #[tokio::test]
    async fn no_runner_is_reported_after_two_reruns() {
        let mut gh = script(vec![
            attempt(1, "completed", "failure"),
            attempt(2, "completed", "failure"),
            attempt(3, "completed", "failure"),
        ]);
        gh.jobs = vec![no_runner_job()];
        let f = fixture(true, gh).await;
        for _ in 0..5 {
            f.watcher.tick().await;
        }
        assert_eq!(*f.gh.reruns.lock().unwrap(), [7, 7]);
        assert_eq!(ci_events(&f.store).await.len(), 1);
        let msgs = human_messages(&f.store).await;
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].contains("check (macos-latest) cancelled, no steps run"));
        assert!(msgs[0].contains("not acquired by Runner"));
        assert!(msgs[0].contains("attempt 3"));
    }

    #[tokio::test]
    async fn a_real_failure_beside_a_no_runner_job_is_reported() {
        let mut gh = script(vec![attempt(1, "completed", "failure")]);
        gh.jobs = vec![no_runner_job(), real_failure("check (ubuntu-latest)")];
        let f = fixture(true, gh).await;
        f.watcher.tick().await;
        assert!(f.gh.reruns.lock().unwrap().is_empty());
        let msgs = human_messages(&f.store).await;
        assert!(msgs[0].contains("check (ubuntu-latest) failure at step 'Run just test'"));
        let events = ci_events(&f.store).await;
        assert!(
            events[0].data["failures"]
                .as_str()
                .unwrap()
                .contains("at step 'Run just test'")
        );
    }

    /// Cut from the log of a real failed run.
    const TEST_LOG: &str = concat!(
        "check\tRun just test\t2026-11-17T17:58:48.90Z \x1b[31;1m        FAIL\x1b[0m [   0.042s] (1364/2014) ",
        "\x1b[35;1mbridle-daemon\x1b[0m \x1b[36mticket_file::tests\x1b[0m\x1b[36m::\x1b[0m\x1b[34;1mintegrating\x1b[0m\n",
        "check\tRun just test\t2026-11-17T17:58:48.90Z     \x1b[31;1mthread 'ticket_file::tests::integrating' (40582) ",
        "panicked at crates/bridle-daemon/src/ticket_file.rs:196:9:\x1b[0m\n",
        "check\tRun just test\t2026-11-17T17:58:48.90Z     \x1b[31;1massertion failed: note.is_empty()\x1b[0m\n",
        "check\tRun just test\t2026-11-17T17:59:41.07Z \x1b[31;1m        FAIL\x1b[0m [   0.042s] (1364/2014) ",
        "bridle-daemon ticket_file::tests::integrating\n",
    );

    #[tokio::test]
    async fn a_failed_test_run_names_the_job_test_and_first_panic() {
        let mut gh = script(vec![attempt(1, "completed", "failure")]);
        gh.jobs = vec![real_failure("check (ubuntu-latest)")];
        gh.log = TEST_LOG;
        let f = fixture(true, gh).await;
        f.watcher.tick().await;
        let expected = "check (ubuntu-latest) failure at step 'Run just test' \
            (Process completed with exit code 101.), \
            failed tests: bridle-daemon ticket_file::tests::integrating, \
            first panic: thread 'ticket_file::tests::integrating' (40582) panicked at \
            crates/bridle-daemon/src/ticket_file.rs:196:9: assertion failed: note.is_empty()";
        assert_eq!(
            f.watcher.last().unwrap().failures.as_deref(),
            Some(expected)
        );
        assert!(human_messages(&f.store).await[0].contains(expected));
    }

    #[test]
    fn parses_gh_job_and_annotation_replies() {
        let jobs = parse_jobs(
            r#"{"jobs":[
                {"databaseId":1,"name":"ok","conclusion":"success","steps":[]},
                {"databaseId":2,"name":"mac","conclusion":"cancelled","steps":[]},
                {"databaseId":3,"name":"linux","conclusion":"failure","steps":[
                    {"name":"checkout","conclusion":"success"},
                    {"name":"test","conclusion":"failure"}]}]}"#,
        )
        .unwrap();
        let [mac @ Job { id: 2, .. }, linux @ Job { id: 3, .. }] = jobs.as_slice() else {
            panic!("{jobs:?}");
        };
        assert!(!mac.ran_steps && mac.failed_step.is_none());
        assert!(linux.ran_steps);
        assert_eq!(linux.failed_step.as_deref(), Some("test"));
        let notes = parse_annotations(
            r#"[{"annotation_level":"failure","message":"The job was not acquired by Runner"},
                {"annotation_level":"notice","message":"capacity"}]"#,
        )
        .unwrap();
        assert_eq!(notes, ["The job was not acquired by Runner"]);
    }
}
