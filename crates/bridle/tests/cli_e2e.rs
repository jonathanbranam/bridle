//! End-to-end test of the real `bridle` binary against a real (but
//! fake-claude-backed) daemon: `serve` as a child process, then a sequence
//! of CLI subcommands against it, then `serve --detach` + `daemons`. No
//! real `claude` is ever spawned.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

fn bridle_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_bridle"))
}

/// The fake claude, launched as one exec of the real interpreter. `#!/usr/bin/env python3`
/// resolves through the pyenv shim (bash, bash, python: three execs per fake agent), so this
/// asks the interpreter once for its own path and runs a copy of the script whose shebang names
/// it. Falls back to the script itself when no interpreter answers (br-yw8b).
fn fake_claude_path() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../bridle-claude/tests/fake-claude.py")
            .canonicalize()
            .expect("fake-claude.py exists");
        direct_launcher(&script).unwrap_or(script)
    })
    .clone()
}

fn direct_launcher(script: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let out = std::process::Command::new("python3")
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .ok()?;
    let interpreter = String::from_utf8(out.stdout).ok()?.trim().to_string();
    if !out.status.success() || !Path::new(&interpreter).is_absolute() {
        return None;
    }
    let body = std::fs::read_to_string(script).ok()?;
    let rest = body.strip_prefix("#!")?.split_once('\n')?.1;
    let content = format!("#!{interpreter}\n{rest}");
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut hasher);
    let dir = std::env::temp_dir().join("bridle-fake-claude");
    std::fs::create_dir_all(&dir).ok()?;
    let target = dir.join(format!("fake-claude-{:016x}.py", hasher.finish()));
    if !target.exists() {
        // Write-then-rename so a parallel test binary never execs a half-written file.
        let tmp = dir.join(format!(".tmp-{}", std::process::id()));
        std::fs::write(&tmp, &content).ok()?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).ok()?;
        std::fs::rename(&tmp, &target).ok()?;
    }
    Some(target)
}

fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).expect("mkdir repo");
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&["init", "-q", "-b", "main"]);
    run(&[
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=Test",
        "commit",
        "--allow-empty",
        "-q",
        "-m",
        "init",
    ]);
}

/// This test suite may itself be running under bridle (as one of its own
/// agents), which sets these in its own environment. The `bridle` child
/// processes spawned here must not inherit them — otherwise they'd talk to
/// that real daemon instead of the one this test starts, as happened once
/// (see docs/tickets/open/v1-follow-ups-from-the-build-9c6e.md).
/// Mirrors the CLAUDE*/BRIDLE_TOKEN stripping in
/// `bridle_claude::command::env_removal_keys`, extended to every BRIDLE_*
/// var the CLI itself reads for discovery.
fn strip_bridle_env(cmd: &mut Command) -> &mut Command {
    cmd.env_remove("CLAUDECODE")
        .env_remove("BRIDLE_URL")
        .env_remove("BRIDLE_TOKEN")
        .env_remove("BRIDLE_AGENT_ID")
        .env_remove("BRIDLE_AGENT_NAME")
        .env_remove("BRIDLE_PROJECT")
        .env_remove("BRIDLE_SENDER_PROJECT")
}

/// Hang guard for every wait in this file: a passing test never waits this
/// long, only a genuinely hung one does. Waits are on conditions, never on
/// elapsed time, so a loaded machine can't fail a test that would pass.
const HANG_GUARD: Duration = Duration::from_secs(180);

/// Polls `f` until it returns `Some`, or panics after [`HANG_GUARD`].
fn wait_until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + HANG_GUARD;
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits for a daemon we spawned to write `daemon.json`, failing at once if it
/// exited instead: a daemon that died at start-up (its stderr is inherited, so
/// nextest shows why) never writes the file, and polling on would just burn
/// the whole hang guard before reporting a misleading timeout.
fn wait_for_daemon(child: &mut Child, daemon_json: &Path) {
    wait_until(&daemon_json.display().to_string(), || {
        if let Some(status) = child.try_wait().expect("poll daemon") {
            panic!(
                "daemon exited ({status}) before writing {}",
                daemon_json.display()
            );
        }
        daemon_json.is_file().then_some(())
    });
}

/// Waits for w1's first turn to complete (polls `agents --all --json`).
fn wait_for_first_turn(cwd: &Path, home: &Path) {
    wait_until("w1's first turn to finish", || {
        let (ok, out, err) = run_cli(cwd, home, &["agents", "--all", "--json"]);
        assert!(ok, "agents failed: {err}");
        let agents: serde_json::Value = serde_json::from_str(&out).expect("agents json");
        let w1 = agents
            .as_array()
            .expect("array")
            .iter()
            .find(|a| a["name"] == "w1")
            .expect("w1 present");
        (w1["turns"].as_u64().unwrap_or(0) >= 1 && w1["state"] == "idle").then_some(())
    });
}

/// Runs the real `bridle` binary and returns (succeeded, stdout, stderr).
fn run_cli(cwd: &Path, home: &Path, args: &[&str]) -> (bool, String, String) {
    let mut cmd = Command::new(bridle_bin());
    cmd.args(args)
        .current_dir(cwd)
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", home);
    strip_bridle_env(&mut cmd);
    let out = cmd.output().expect("run bridle");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Kills and reaps the child on drop, so a failed assertion doesn't leak a
/// background daemon process.
struct DaemonGuard(Child);

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Same purpose as [`DaemonGuard`], for `serve --detach`: the CLI process we
/// run is only the launcher, and exits once the real daemon (re-exec'd into
/// its own process group) reports healthy, so there's no `Child` to hold. A
/// panicking assertion between detach and the test's own `stop-daemon` call
/// would otherwise leak that daemon against a tempdir that's about to be
/// deleted.
struct DetachedDaemonGuard(i32);

impl Drop for DetachedDaemonGuard {
    fn drop(&mut self) {
        let _ = kill(Pid::from_raw(self.0), Signal::SIGKILL);
    }
}

#[test]
fn cli_end_to_end_against_a_foreground_daemon() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    // No `--workspace`: it defaults to the repo's parent, so `repo` is a
    // child of the workspace and the CLI's cwd-walk discovery (from `repo`)
    // finds `.bridle/daemon.json` there.
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    // `spawn worker --name w1 --prompt hi --json`
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "spawn", "worker", "--name", "w1", "--prompt", "hi", "--json",
        ],
    );
    assert!(ok, "spawn failed: {err}");
    let agent: serde_json::Value = serde_json::from_str(&out).expect("agent json");
    assert_eq!(agent["name"], "w1");
    let agent_id = agent["id"].as_str().expect("agent id").to_string();

    // Wait for the first turn to complete (poll `agents --all --json`).
    wait_for_first_turn(&repo, &home);

    // `send w1 hello --json`
    let (ok, out, err) = run_cli(&repo, &home, &["send", "w1", "hello", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("message json");
    assert_eq!(msgs[0]["to"], agent_id);

    // `logs w1` (readable rendering; just check it runs and prints something).
    let (ok, out, err) = run_cli(&repo, &home, &["logs", "w1"]);
    assert!(ok, "logs failed: {err}");
    assert!(!out.trim().is_empty(), "expected some rendered log output");

    // `status --json`
    let (ok, out, err) = run_cli(&repo, &home, &["status", "--json"]);
    assert!(ok, "status failed: {err}");
    let status: serde_json::Value = serde_json::from_str(&out).expect("status json");
    assert_eq!(status["principal"], "human");

    // `stop w1`
    let (ok, out, err) = run_cli(&repo, &home, &["stop", "w1", "--json"]);
    assert!(ok, "stop failed: {err}");
    let stopped: serde_json::Value = serde_json::from_str(&out).expect("stopped agent json");
    assert_eq!(stopped["state"], "stopped");

    // `rm w1`
    let (ok, _out, err) = run_cli(&repo, &home, &["rm", "w1"]);
    assert!(ok, "rm failed: {err}");

    // `token create orchestrator --json`
    let (ok, out, err) = run_cli(&repo, &home, &["token", "create", "orchestrator", "--json"]);
    assert!(ok, "token create failed: {err}");
    let created: serde_json::Value = serde_json::from_str(&out).expect("token created json");
    assert_eq!(created["principal"], "external:orchestrator");

    // `token list --json`
    let (ok, out, err) = run_cli(&repo, &home, &["token", "list", "--json"]);
    assert!(ok, "token list failed: {err}");
    let tokens: serde_json::Value = serde_json::from_str(&out).expect("token list json");
    let orchestrator = tokens
        .as_array()
        .expect("array")
        .iter()
        .find(|t| t["name"] == "orchestrator")
        .expect("orchestrator token listed");
    assert_eq!(orchestrator["revoked"], false);
    assert!(
        orchestrator.get("token").is_none(),
        "token list must never carry the secret: {orchestrator}"
    );

    // `token revoke orchestrator`
    let (ok, _out, err) = run_cli(&repo, &home, &["token", "revoke", "orchestrator"]);
    assert!(ok, "token revoke failed: {err}");

    let (ok, out, err) = run_cli(&repo, &home, &["token", "list", "--json"]);
    assert!(ok, "token list after revoke failed: {err}");
    let tokens: serde_json::Value = serde_json::from_str(&out).expect("token list json");
    let orchestrator = tokens
        .as_array()
        .expect("array")
        .iter()
        .find(|t| t["name"] == "orchestrator")
        .expect("orchestrator token still listed");
    assert_eq!(orchestrator["revoked"], true);

    // `stop-daemon`
    let (ok, out, err) = run_cli(&repo, &home, &["stop-daemon"]);
    assert!(ok, "stop-daemon failed: {err}");
    assert!(
        out.contains("requested shutdown") && out.contains("shutdown complete"),
        "{out}"
    );
    assert!(
        !daemon_json.exists(),
        "daemon.json should be removed on clean shutdown"
    );

    let status = guard
        .0
        .wait_or_kill()
        .expect("daemon process should exit after stop-daemon");
    assert!(status.success(), "daemon exited with {status:?}");
}

/// Ticket 9c63's client-side half: a read command run as a plain Claude Code
/// session (`$CLAUDECODE` set, no `$BRIDLE_TOKEN`) must not error out before
/// even sending a request — it should succeed, unauthenticated, against the
/// daemon's own tolerance for a token-less `GET` (docs/design/agent-host/
/// principals.md, "Read access without a token").
#[test]
fn read_command_succeeds_with_no_token_when_claudecode_is_set() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    // Same as `run_cli`, but with `$CLAUDECODE` set and no `$BRIDLE_TOKEN` —
    // the case that used to fail client-side (crates/bridle-api/src/
    // discovery.rs's `resolve_token`) before any request went out.
    let mut cmd = Command::new(bridle_bin());
    cmd.args(["status", "--json"])
        .current_dir(&repo)
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home);
    strip_bridle_env(&mut cmd);
    cmd.env("CLAUDECODE", "1");
    let out = cmd.output().expect("run bridle status");
    assert!(
        out.status.success(),
        "status with CLAUDECODE set and no token should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let status: serde_json::Value = serde_json::from_slice(&out.stdout).expect("status json");
    assert_eq!(status["principal"], "local");
}

#[test]
fn serve_detach_returns_once_healthy_and_daemons_lists_it() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    // The manager autostarts by default; this test counts agents.
    std::fs::create_dir_all(repo.join(".bridle")).expect("mkdir .bridle");
    std::fs::write(
        repo.join(".bridle/config.toml"),
        "[roles.manager]\nautostart = false\n",
    )
    .expect("write config");
    let workspace = tmp.path().join("ws");
    let home = tmp.path().join("home");

    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "--json",
            "serve",
            "--repo",
            repo.to_str().expect("utf8 path"),
            "--workspace",
            workspace.to_str().expect("utf8 path"),
            "--listen",
            "127.0.0.1:0",
            "--detach",
        ],
    );
    assert!(ok, "serve --detach failed: {err}");
    let info: serde_json::Value = serde_json::from_str(&out).expect("detach json");
    let _guard = DetachedDaemonGuard(info["pid"].as_i64().expect("pid") as i32);
    assert!(
        info["url"].as_str().expect("url").starts_with("http://"),
        "{info}"
    );

    // A second, stale-looking registry entry: alive pid (this test process's
    // own), but nothing listening on its port, so `daemons` can't reach its
    // `/v1/health` and must show `agents: null` rather than hang or fail.
    let dead_registry_dir = home.join("daemons");
    std::fs::create_dir_all(&dead_registry_dir).expect("mkdir registry dir");
    std::fs::write(
        dead_registry_dir.join("unreachable.json"),
        format!(
            r#"{{"project":"unreachable","workspace":"/tmp/nowhere","repo":"/tmp/nowhere",
                "url":"http://127.0.0.1:1","pid":{},"started_at":"{}",
                "version":"0.0.0"}}"#,
            std::process::id(),
            // Not in the past: a live pid that started after `started_at` is a reused pid
            // (br-68u2) and the registry drops it.
            chrono::Utc::now().to_rfc3339()
        ),
    )
    .expect("write stale registry entry");

    let (ok, out, err) = run_cli(&repo, &home, &["daemons", "--json"]);
    assert!(ok, "daemons failed: {err}");
    let list: serde_json::Value = serde_json::from_str(&out).expect("daemons json");
    let ws_str = workspace.to_string_lossy().into_owned();
    let entry = list
        .as_array()
        .expect("array")
        .iter()
        .find(|d| d["workspace"] == ws_str)
        .unwrap_or_else(|| panic!("expected the detached daemon in the registry: {list}"));
    assert_eq!(
        entry["agents"], 0,
        "no agents spawned yet, and health answered: {entry}"
    );

    let unreachable = list
        .as_array()
        .expect("array")
        .iter()
        .find(|d| d["project"] == "unreachable")
        .unwrap_or_else(|| panic!("expected the stale entry in the registry: {list}"));
    assert!(
        unreachable["agents"].is_null(),
        "unreachable daemon should show no agent count: {unreachable}"
    );

    // This daemon's workspace isn't an ancestor of `repo` (explicit
    // `--workspace`), so discover it from inside the workspace instead.
    let (ok, _out, err) = run_cli(&workspace, &home, &["stop-daemon"]);
    assert!(ok, "stop-daemon failed: {err}");
}

/// SIGINT must shut the daemon down cleanly, not panic it: regression test
/// for the `spawn_blocking().await.expect(...)` panics in `Store::open`/
/// `with_conn`, which turned an ordinary `JoinError::Cancelled` (queued
/// blocking store tasks dropped during shutdown) into a real panic.
#[test]
fn sigint_shuts_down_cleanly_while_idle() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    strip_bridle_env(&mut serve_cmd);
    let mut child = serve_cmd.spawn().expect("spawn bridle serve");
    let pid = child.id();
    let mut stderr = child.stderr.take().expect("piped stderr");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    kill(Pid::from_raw(pid as i32), Signal::SIGINT).expect("send SIGINT");

    let status = guard
        .0
        .wait_or_kill()
        .expect("daemon process should exit after SIGINT");

    let mut stderr_text = String::new();
    stderr
        .read_to_string(&mut stderr_text)
        .expect("read daemon stderr");

    assert!(status.success(), "daemon exited with {status:?}");
    assert!(
        !stderr_text.contains("panicked"),
        "daemon panicked on shutdown:\n{stderr_text}"
    );
    assert!(
        !daemon_json.exists(),
        "daemon.json should be removed on clean shutdown"
    );
}

/// Same as above, but sends SIGINT immediately after spawning an agent
/// (before its first turn completes), so a store call has a real chance of
/// being in flight when the shutdown-triggered blocking-task cancellation
/// happens.
#[test]
fn sigint_shuts_down_cleanly_with_a_store_call_in_flight() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");
    // Spawns 8 workers, more than the default max_workers.
    std::fs::create_dir_all(repo.join(".bridle")).expect("mkdir .bridle");
    std::fs::write(
        repo.join(".bridle/config.toml"),
        "[budget]\nmax_workers = 8\n",
    )
    .expect("write config");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    strip_bridle_env(&mut serve_cmd);
    let mut child = serve_cmd.spawn().expect("spawn bridle serve");
    let pid = child.id();
    let mut stderr = child.stderr.take().expect("piped stderr");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    for i in 0..8 {
        let (ok, _out, err) = run_cli(
            &repo,
            &home,
            &[
                "spawn",
                "worker",
                "--name",
                &format!("w{i}"),
                "--prompt",
                "hi",
            ],
        );
        assert!(ok, "spawn failed: {err}");
    }

    kill(Pid::from_raw(pid as i32), Signal::SIGINT).expect("send SIGINT");

    // Stopping 8 agents concurrently is capped at `stop_grace` (30s) + 5s
    // by the daemon itself (see `lib.rs`'s shutdown sequence); give it that
    // much plus real margin for a loaded machine (measured up to ~42s with
    // several full `cargo nextest run --workspace` runs going at once)
    // rather than the idle-daemon 10s used elsewhere in this file, so a
    // busy machine doesn't get SIGKILLed mid-shutdown.
    let status = guard
        .0
        .wait_or_kill()
        .expect("daemon process should exit after SIGINT");

    let mut stderr_text = String::new();
    stderr
        .read_to_string(&mut stderr_text)
        .expect("read daemon stderr");

    assert!(status.success(), "daemon exited with {status:?}");
    assert!(
        !stderr_text.contains("panicked"),
        "daemon panicked on shutdown:\n{stderr_text}"
    );
}

/// Test `bridle inbox show <id>` and `bridle inbox read <id>`.
#[test]
fn inbox_show_and_read_commands() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    // Spawn a worker
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "spawn", "worker", "--name", "w1", "--prompt", "hi", "--json",
        ],
    );
    assert!(ok, "spawn failed: {err}");
    let _: serde_json::Value = serde_json::from_str(&out).expect("agent json");

    // Wait for the first turn to complete
    wait_for_first_turn(&repo, &home);

    // Send a message from w1 to human
    let (ok, out, err) = run_cli(&repo, &home, &["send", "human", "hello", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("message json");
    let msg_id = msgs[0]["id"].as_str().expect("message id").to_string();

    // Test `bridle inbox show <id> --mark-read`
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "show", &msg_id, "--mark-read"]);
    assert!(ok, "inbox show failed: {err}");
    assert!(
        out.contains("From:"),
        "expected From: header in output: {out}"
    );
    assert!(
        out.contains("hello"),
        "expected message body in output: {out}"
    );
    assert!(
        out.contains("Reply with: bridle send --reply-to m-"),
        "expected reply command in output: {out}"
    );

    // Verify message was marked read (check via json output)
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "--json"]);
    assert!(ok, "inbox failed: {err}");
    let inbox: serde_json::Value = serde_json::from_str(&out).expect("inbox json");
    let messages = inbox["messages"]
        .as_array()
        .expect("messages array")
        .iter()
        .filter(|m| m["id"] == msg_id)
        .collect::<Vec<_>>();
    assert!(
        messages.is_empty(),
        "message should be read and not appear in unread inbox"
    );

    // Send another message
    let (ok, out, err) = run_cli(&repo, &home, &["send", "human", "hello2", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("message json");
    let msg_id2 = msgs[0]["id"].as_str().expect("message id").to_string();

    // `bridle inbox show <id>` leaves the message unread by default
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "show", &msg_id2]);
    assert!(ok, "inbox show failed: {err}");
    assert!(
        out.contains("hello2"),
        "expected message body in output: {out}"
    );

    // Verify message is still unread
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "--json"]);
    assert!(ok, "inbox failed: {err}");
    let inbox: serde_json::Value = serde_json::from_str(&out).expect("inbox json");
    let messages = inbox["messages"]
        .as_array()
        .expect("messages array")
        .iter()
        .filter(|m| m["id"] == msg_id2)
        .collect::<Vec<_>>();
    assert!(
        !messages.is_empty(),
        "message should still be unread in inbox"
    );

    // Test `bridle inbox read <id>` to mark it read
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "read", &msg_id2]);
    assert!(ok, "inbox read failed: {err}");
    assert!(
        out.contains("marked") && out.contains("read"),
        "expected marked read output: {out}"
    );

    // Verify message is now read
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "--json"]);
    assert!(ok, "inbox failed: {err}");
    let inbox: serde_json::Value = serde_json::from_str(&out).expect("inbox json");
    let messages = inbox["messages"]
        .as_array()
        .expect("messages array")
        .iter()
        .filter(|m| m["id"] == msg_id2)
        .collect::<Vec<_>>();
    assert!(
        messages.is_empty(),
        "message should be read and not appear in unread inbox"
    );

    // Test `bridle inbox read` with multiple ids
    let (ok, out, err) = run_cli(&repo, &home, &["send", "human", "msg3", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("message json");
    let msg_id3 = msgs[0]["id"].as_str().expect("message id").to_string();

    let (ok, out, err) = run_cli(&repo, &home, &["send", "human", "msg4", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("message json");
    let msg_id4 = msgs[0]["id"].as_str().expect("message id").to_string();

    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "read", &msg_id3, &msg_id4]);
    assert!(ok, "inbox read multiple failed: {err}");
    assert!(
        out.contains(&msg_id3) && out.contains(&msg_id4),
        "expected both ids in output: {out}"
    );

    // Verify both messages are marked read
    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "--json"]);
    assert!(ok, "inbox failed: {err}");
    let inbox: serde_json::Value = serde_json::from_str(&out).expect("inbox json");
    let messages = inbox["messages"]
        .as_array()
        .expect("messages array")
        .iter()
        .filter(|m| m["id"] == msg_id3 || m["id"] == msg_id4)
        .collect::<Vec<_>>();
    assert!(
        messages.is_empty(),
        "both messages should be read and not appear in unread inbox"
    );

    let _ = guard.0.kill();
}

/// A small extension so the foreground-daemon tests can wait for the child
/// to exit after asking it to stop, without pulling in a whole
/// process-management crate for one call. Only [`HANG_GUARD`] bounds it, and
/// a child still running then is killed so it can't outlive the test.
trait WaitOrKill {
    fn wait_or_kill(&mut self) -> std::io::Result<std::process::ExitStatus>;
}

impl WaitOrKill for Child {
    fn wait_or_kill(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let deadline = Instant::now() + HANG_GUARD;
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                let _ = self.kill();
                return self.wait();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

const GOOD_SPEC: &str = "## Purpose\n\nx\n\n## Requirements\n\n### Requirement: Works {#r-7fa2}\n\nIt SHALL work.\n\n#### Scenario: Works {#s-7fa3}\n\n*Verification*: **executable**\n\n- **WHEN** it runs\n- **THEN** it works\n";
const NO_ID_SPEC: &str = "## Purpose\n\nx\n\n## Requirements\n\n### Requirement: Works\n\nIt SHALL work.\n\n#### Scenario: Works\n\n*Verification*: **executable**\n\n- **WHEN** it runs\n- **THEN** it works\n";

fn spec_dir(name: &str, text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let specs = dir.path().join("design/specs");
    std::fs::create_dir_all(&specs).expect("mkdir");
    std::fs::write(specs.join(name), text).expect("write spec");
    dir
}

#[test]
fn spec_check_good_spec_passes() {
    let dir = spec_dir("a.md", GOOD_SPEC);
    let home = tempfile::tempdir().expect("home");
    let (ok, out, _) = run_cli(dir.path(), home.path(), &["spec", "check"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("1 file(s) checked: 0 error(s), 0 warning(s)"),
        "{out}"
    );
}

#[test]
fn spec_check_bad_spec_prints_several_diagnostics_and_fails() {
    let dir = spec_dir(
        "bad.md",
        "## Requirements\n\n### Requirement: A {#nope}\n\ntext\n\n### Requirement: B {#r-7fa2 bogus}\n\ntext\n",
    );
    let home = tempfile::tempdir().expect("home");
    let (ok, out, _) = run_cli(dir.path(), home.path(), &["spec", "check"]);
    assert!(!ok);
    assert!(out.contains("bad.md:3:"), "{out}");
    assert!(out.contains("bad.md:7:"), "{out}");
    let errors = out.lines().filter(|l| l.contains("bad.md:")).count();
    assert!(errors >= 2, "{out}");
}

#[test]
fn spec_check_missing_ids_warn_unless_required() {
    let dir = spec_dir("a.md", NO_ID_SPEC);
    let home = tempfile::tempdir().expect("home");
    let (ok, out, _) = run_cli(dir.path(), home.path(), &["spec", "check"]);
    assert!(ok, "{out}");
    assert!(out.contains("warning: requirement"), "{out}");
    assert!(out.contains("0 error(s), 1 warning(s)"), "{out}");

    let (ok, out, _) = run_cli(dir.path(), home.path(), &["spec", "check", "--require-ids"]);
    assert!(!ok);
    assert!(out.contains("1 error(s), 0 warning(s)"), "{out}");
}

#[test]
fn spec_check_json_and_root_override() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("openspec/specs/x")).expect("mkdir");
    std::fs::write(dir.path().join("openspec/specs/x/spec.md"), NO_ID_SPEC).expect("write");
    let home = tempfile::tempdir().expect("home");
    let (ok, out, _) = run_cli(
        dir.path(),
        home.path(),
        &["--json", "spec", "check", "--root", "openspec/specs"],
    );
    assert!(ok, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(v["files"], 1);
    assert_eq!(v["warnings"], 1);
    assert_eq!(v["diagnostics"][0]["severity"], "warning");
    assert_eq!(v["diagnostics"][0]["column"], 1);
}

fn export_fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spec-export")
}

#[test]
fn spec_export_gherkin_matches_golden_and_omits_non_executable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = tempfile::tempdir().expect("home");
    let specs = export_fixture().join("design/specs");
    let (ok, out, err) = run_cli(
        dir.path(),
        home.path(),
        &[
            "spec",
            "export",
            "--format",
            "gherkin",
            specs.to_str().expect("utf8"),
        ],
    );
    assert!(ok, "{out}{err}");
    // No --out: the default cache dir, under the cwd.
    let feature = dir.path().join(".bridle/cache/features/widgets.feature");
    let got = std::fs::read_to_string(&feature).expect("feature written");
    let want = std::fs::read_to_string(export_fixture().join("widgets.feature")).expect("golden");
    assert_eq!(got, want);
    assert!(got.contains("@s-b310") && !got.contains("s-b311"));
}

#[test]
fn spec_export_json_has_ids_and_every_scenario() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = tempfile::tempdir().expect("home");
    let (ok, out, err) = run_cli(
        dir.path(),
        home.path(),
        &[
            "spec",
            "export",
            "--format",
            "json",
            "--root",
            export_fixture()
                .join("design/specs")
                .to_str()
                .expect("utf8"),
        ],
    );
    assert!(ok, "{out}{err}");
    let got: serde_json::Value = serde_json::from_str(&out).expect("json on stdout");
    let mut want: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(export_fixture().join("widgets.json")).expect("golden"),
    )
    .expect("golden json");
    // `file` is the path as given, which differs per machine.
    want["specs"][0]["file"] = got["specs"][0]["file"].clone();
    assert_eq!(got, want);
}

fn exported_scenario_ids(json: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(json).expect("json on stdout");
    v["specs"]
        .as_array()
        .expect("specs")
        .iter()
        .flat_map(|s| s["requirements"].as_array().expect("reqs"))
        .flat_map(|r| r["scenarios"].as_array().expect("scenarios"))
        .map(|s| s["id"].as_str().expect("id").to_string())
        .collect()
}

#[test]
fn spec_export_scenario_filter_selects_scenarios_and_requirements() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = tempfile::tempdir().expect("home");
    let specs = export_fixture().join("design/specs");
    let export = |extra: &[&str]| {
        let mut args = vec!["spec", "export", "--format", "json", "--root"];
        args.push(specs.to_str().expect("utf8"));
        args.extend_from_slice(extra);
        run_cli(dir.path(), home.path(), &args)
    };

    let (ok, out, err) = export(&["--scenario", "s-b312"]);
    assert!(ok, "{out}{err}");
    assert_eq!(exported_scenario_ids(&out), ["s-b312"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(
        v["specs"][0]["requirements"]
            .as_array()
            .expect("reqs")
            .len(),
        1
    );

    // A requirement id selects all its scenarios; repeats add up.
    let (ok, out, err) = export(&["--scenario", "r-7fa2", "--scenario", "s-b312"]);
    assert!(ok, "{out}{err}");
    assert_eq!(exported_scenario_ids(&out), ["s-b310", "s-b311", "s-b312"]);

    // Gherkin: the requirement with nothing selected is gone.
    let (ok, out, err) = run_cli(
        dir.path(),
        home.path(),
        &[
            "spec",
            "export",
            "--format",
            "gherkin",
            "--scenario",
            "s-b310",
            specs.to_str().expect("utf8"),
        ],
    );
    assert!(ok, "{out}{err}");
    let got = std::fs::read_to_string(dir.path().join(".bridle/cache/features/widgets.feature"))
        .expect("feature");
    assert!(
        got.contains("@s-b310") && !got.contains("Colouring"),
        "{got}"
    );
}

#[test]
fn spec_export_task_selects_the_tasks_impact() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let specs = export_fixture().join("design/specs");
    let specs = specs.to_str().expect("utf8");

    let (ok, out, err) = run_cli(&repo, &home, &["task", "new", "t", "-k", "chore", "--json"]);
    assert!(ok, "task new failed: {err}");
    let id = serde_json::from_str::<serde_json::Value>(&out).expect("task json")["id"]
        .as_str()
        .expect("id")
        .to_string();

    let export = [
        "spec", "export", "--format", "json", "--root", specs, "--task",
    ];
    let with_task = |id: &str| {
        let mut args = export.to_vec();
        args.push(id);
        run_cli(&repo, &home, &args)
    };
    let (ok, _, err) = with_task(&id);
    assert!(!ok);
    assert!(err.contains("declares no impact"), "{err}");

    let (ok, _, err) = run_cli(
        &repo,
        &home,
        &[
            "impact",
            "set",
            &id,
            "--modify",
            "s-b312",
            "--add-under",
            "r-7fa2",
        ],
    );
    assert!(ok, "impact set failed: {err}");
    let (ok, out, err) = with_task(&id);
    assert!(ok, "{out}{err}");
    assert_eq!(exported_scenario_ids(&out), ["s-b310", "s-b311", "s-b312"]);
}

#[test]
fn spec_export_refuses_specs_with_errors() {
    let dir = spec_dir(
        "bad.md",
        "## Requirements\n\n### Requirement: A {#nope}\n\ntext\n",
    );
    let home = tempfile::tempdir().expect("home");
    let (ok, out, err) = run_cli(
        dir.path(),
        home.path(),
        &["spec", "export", "--format", "gherkin"],
    );
    assert!(!ok);
    assert!(err.contains("bad.md:3:"), "{out}{err}");
    assert!(!dir.path().join(".bridle/cache/features").exists());
}

fn start_daemon(tmp: &Path) -> (DaemonGuard, PathBuf, PathBuf) {
    let repo = tmp.join("repo");
    init_repo(&repo);
    let home = tmp.join("home");
    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let mut guard = DaemonGuard(serve_cmd.spawn().expect("spawn bridle serve"));
    wait_for_daemon(&mut guard.0, &tmp.join(".bridle/daemon.json"));
    (guard, repo, home)
}

fn spawn_cli(cwd: &Path, home: &Path, args: &[&str]) -> Child {
    let mut cmd = Command::new(bridle_bin());
    cmd.args(args)
        .current_dir(cwd)
        .env("BRIDLE_HOME", home)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    strip_bridle_env(&mut cmd);
    cmd.spawn().expect("spawn bridle")
}

#[test]
fn wait_returns_on_state_change_message_timeout_and_already_in_state() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());

    let (ok, out, err) = run_cli(&repo, &home, &["task", "new", "t", "-k", "chore", "--json"]);
    assert!(ok, "task new failed: {err}");
    let id = serde_json::from_str::<serde_json::Value>(&out).expect("task json")["id"]
        .as_str()
        .expect("id")
        .to_string();

    // Times out: exit 4, distinct from success (1) and unreachable (3).
    let waiter = spawn_cli(&repo, &home, &["wait", &id, "--timeout", "1"]);
    let out = waiter.wait_with_output().expect("wait output");
    assert_eq!(out.status.code(), Some(4));

    // Returns on a state change.
    let waiter = spawn_cli(&repo, &home, &["wait", &id, "--until", "planned"]);
    std::thread::sleep(Duration::from_millis(800));
    let (ok, _, err) = run_cli(&repo, &home, &["task", "ready", &id]);
    assert!(ok, "ready failed: {err}");
    let (ok, _, err) = run_cli(&repo, &home, &["task", "plan", &id]);
    assert!(ok, "plan failed: {err}");
    let out = waiter.wait_with_output().expect("wait output");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("{id} is planned")
    );

    // Already in the state: returns at once.
    let (ok, out, err) = run_cli(&repo, &home, &["wait", &id, "--until", "planned", "--json"]);
    assert!(ok, "wait failed: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("wait json");
    assert_eq!(v["result"], "state");
    assert_eq!(v["state"], "planned");

    // --or-message returns on a message to the caller.
    let waiter = spawn_cli(&repo, &home, &["wait", &id, "--or-message", "--json"]);
    std::thread::sleep(Duration::from_millis(800));
    let (ok, _, err) = run_cli(&repo, &home, &["send", "human", "ping"]);
    assert!(ok, "send failed: {err}");
    let out = waiter.wait_with_output().expect("wait output");
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("wait json");
    assert_eq!(v["result"], "message");
}

fn arch_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("design/architecture");
    std::fs::create_dir_all(&root).expect("mkdir");
    for (name, text) in files {
        std::fs::write(root.join(name), text).expect("write");
    }
    dir
}

#[test]
fn arch_list_lists_and_filters_invariants() {
    let dir = arch_dir(&[
        ("a.md", "## Engine referees {#a-12cd invariant}\nx\n"),
        (
            "b.md",
            "## Use SQLite {#a-00ff}\ny\n\n**Alternatives rejected:** Postgres\n",
        ),
    ]);
    let home = tempfile::tempdir().expect("home");
    let (ok, out, _) = run_cli(dir.path(), home.path(), &["arch", "list"]);
    assert!(ok);
    assert!(out.contains("a-12cd invariant  Engine referees"), "{out}");
    assert!(out.contains("a-00ff  Use SQLite"), "{out}");
    let (ok, out, _) = run_cli(
        dir.path(),
        home.path(),
        &["--json", "arch", "list", "--invariants"],
    );
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(v.as_array().map(Vec::len), Some(1));
    assert_eq!(v[0]["id"], "a-12cd");
}

#[test]
fn arch_list_rejects_duplicate_and_missing_ids() {
    let dir = arch_dir(&[
        ("a.md", "## X {#a-12cd}\n## No id\n"),
        ("b.md", "## Y {#a-12cd}\n"),
    ]);
    let home = tempfile::tempdir().expect("home");
    let (ok, _, err) = run_cli(dir.path(), home.path(), &["arch", "list"]);
    assert!(!ok);
    assert!(err.contains("a.md:2:9"), "{err}");
    assert!(err.contains("duplicate id"), "{err}");
}

#[test]
fn explore_new_check_conclude_abandon() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = tempfile::tempdir().expect("home");
    let run = |args: &[&str]| run_cli(dir.path(), home.path(), args);
    assert!(run(&["explore", "new", "tw-e41a"]).0);
    let (ok, _, err) = run(&["explore", "new", "tw-e41a"]);
    assert!(!ok && err.contains("already exists"), "{err}");
    assert!(run(&["explore", "check"]).0);
    let doc = dir.path().join("design/explore/tw-e41a/findings.md");
    let before = std::fs::read_to_string(&doc).expect("read");
    assert!(run(&["explore", "conclude", "tw-e41a"]).0);
    let after = std::fs::read_to_string(&doc).expect("read");
    assert_eq!(after, before.replace("status: open", "status: concluded"));
    assert!(run(&["explore", "abandon", "tw-e41a"]).0);
    std::fs::write(&doc, before.replace("status: open", "status: nope")).expect("write");
    let (ok, out, _) = run(&["explore", "check"]);
    assert!(!ok && out.contains("found 'nope'"), "{out}");
}

fn goals_fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/goals")
        .join(name)
}

/// A temp dir whose `design/goals` holds the named fixtures.
fn goals_dir(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let goals = dir.path().join("design/goals");
    std::fs::create_dir_all(&goals).expect("mkdir");
    for n in names {
        std::fs::copy(goals_fixture(n), goals.join(n)).expect("copy fixture");
    }
    dir
}

#[test]
fn goals_list_prints_defaults_and_filters() {
    let dir = goals_dir(&["good.md"]);
    let home = tempfile::tempdir().expect("home");
    let (ok, out, err) = run_cli(dir.path(), home.path(), &["goals", "list"]);
    assert!(ok, "{out}{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[0].contains("g-03") && lines[0].contains("unaddressed"),
        "{out}"
    );
    assert!(
        lines[1].contains("g-04") && lines[1].contains("build"),
        "{out}"
    );
    assert!(
        lines[2].contains("g-05") && lines[2].contains("keep-open"),
        "{out}"
    );

    let (ok, out, _) = run_cli(
        dir.path(),
        home.path(),
        &["goals", "list", "--stance", "build"],
    );
    assert!(ok);
    assert_eq!(out.lines().count(), 1, "{out}");
    let (_, out, _) = run_cli(
        dir.path(),
        home.path(),
        &["goals", "list", "--priority", "next"],
    );
    assert!(out.contains("g-05") && !out.contains("g-04"), "{out}");

    let (ok, out, _) = run_cli(dir.path(), home.path(), &["--json", "goals", "list"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(v["goals"][1]["stance"], "build");
    assert_eq!(v["goals"][2]["stance"], "keep-open");
}

#[test]
fn goals_list_parse_error_exits_nonzero() {
    let dir = goals_dir(&["good.md", "bad.md"]);
    let home = tempfile::tempdir().expect("home");
    let (ok, out, err) = run_cli(dir.path(), home.path(), &["goals", "list"]);
    assert!(!ok, "{out}");
    assert!(
        err.contains("bad.md:2:11: unknown firmness \"hard\""),
        "{err}"
    );
    assert!(out.contains("g-04"), "good goals still listed: {out}");
}

#[test]
fn impact_set_and_show() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());

    let (ok, out, err) = run_cli(&repo, &home, &["task", "new", "t", "-k", "chore", "--json"]);
    assert!(ok, "task new failed: {err}");
    let id = serde_json::from_str::<serde_json::Value>(&out).expect("task json")["id"]
        .as_str()
        .expect("id")
        .to_string();

    let (ok, out, _) = run_cli(&repo, &home, &["impact", "show", &id]);
    assert!(ok);
    assert!(out.contains("no impact declared"), "{out}");

    let (ok, _, err) = run_cli(
        &repo,
        &home,
        &[
            "impact",
            "set",
            &id,
            "--modify",
            "s-b310",
            "--add-under",
            "r-7fa2",
            "--remove",
            "s-11c0",
            "--files",
            "client/**",
            "pkg/**",
        ],
    );
    assert!(ok, "impact set failed: {err}");

    let (ok, out, err) = run_cli(&repo, &home, &["impact", "show", &id, "--json"]);
    assert!(ok, "impact show failed: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("impact json");
    assert_eq!(v["modify"][0], "s-b310");
    assert_eq!(v["add_under"][0], "r-7fa2");
    assert_eq!(v["remove"][0], "s-11c0");
    assert_eq!(v["files"][1], "pkg/**");

    // A malformed id is rejected and leaves the declaration alone.
    let (ok, _, err) = run_cli(&repo, &home, &["impact", "set", &id, "--modify", "zzz"]);
    assert!(!ok);
    assert!(err.contains("bad spec id"), "{err}");

    // A task that is no longer open/planned/claimed can't be changed.
    let (ok, _, err) = run_cli(&repo, &home, &["task", "drop", &id, "--reason", "x"]);
    assert!(ok, "drop failed: {err}");
    let (ok, _, err) = run_cli(&repo, &home, &["impact", "set", &id, "--modify", "s-b310"]);
    assert!(!ok);
    assert!(err.contains("impact can only be set"), "{err}");
}

#[test]
fn arch_propose_creates_arch_revision_task() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);

    // Create design/architecture directory with a valid arch element
    let arch_dir = repo.join("design/architecture");
    std::fs::create_dir_all(&arch_dir).expect("mkdir arch");
    std::fs::write(
        arch_dir.join("elements.md"),
        "## Example Element   {#a-1234}\nThis is an example.",
    )
    .expect("write arch file");

    let (_guard, repo, home) = start_daemon(tmp.path());

    // arch propose creates an arch-revision task
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "arch",
            "propose",
            "--title",
            "Change example",
            "--argument",
            "Reasoning",
        ],
    );
    assert!(ok, "arch propose failed: {err}");
    assert!(out.contains("arch-revision"), "{out}");

    // arch propose --json returns task JSON
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "arch",
            "propose",
            "--title",
            "Change again",
            "--argument",
            "More reasoning",
            "--json",
        ],
    );
    assert!(ok, "arch propose --json failed: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("task json");
    assert_eq!(v["kind"], "arch-revision");
    assert!(v["body"].as_str().unwrap().contains("More reasoning"));
}

#[test]
fn goals_propose_creates_question_task() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);

    // Create design/goals directory with a valid goal
    let goals_dir = repo.join("design/goals");
    std::fs::create_dir_all(&goals_dir).expect("mkdir goals");
    std::fs::write(
        goals_dir.join("example.md"),
        "## Example Goal   {#g-01}\nfirmness: soft · priority: later · stance: unaddressed\n\nAn example goal.\n\n**Why unaddressed:** We don't need it yet.",
    )
    .expect("write goals file");

    let (_guard, repo, home) = start_daemon(tmp.path());

    // goals propose creates a question task
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "goals",
            "propose",
            "g-01",
            "--change",
            "priority=now",
            "--why",
            "We need it sooner",
        ],
    );
    assert!(ok, "goals propose failed: {err}");
    assert!(out.contains("question"), "{out}");

    // goals propose --json returns task JSON
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "goals",
            "propose",
            "g-01",
            "--change",
            "stance=build",
            "--why",
            "Time to build it",
            "--json",
        ],
    );
    assert!(ok, "goals propose --json failed: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("task json");
    assert_eq!(v["kind"], "question");
    assert!(v["body"].as_str().unwrap().contains("stance=build"));
    assert!(v["body"].as_str().unwrap().contains("Time to build it"));
}

#[test]
fn task_done_skips_warning_for_human_claimed_tasks() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    // Create a human to-do
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &["task", "new", "--kind", "bug", "--for-human", "human-task"],
    );
    assert!(ok, "task new failed: {err}");
    assert!(
        out.trim().ends_with(".md"),
        "alias prints the ticket file: {out}"
    );
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &["ticket", "list", "--claimed-by", "human", "--json"],
    );
    assert!(ok, "list failed: {err}");
    let rows: serde_json::Value = serde_json::from_str(&out).expect("rows json");
    let task_id = rows[0]["id"].as_str().expect("task id").to_string();

    // Done the human task and check that no warning is printed
    let (ok, _out, err) = run_cli(&repo, &home, &["task", "done", &task_id]);
    assert!(ok, "task done failed");
    assert!(
        !err.contains("has no summary"),
        "human-claimed task should not warn about missing summary; stderr: {err}"
    );
}

/// cy4q: a human to-do is a normal ticket. `ticket new --for-human` and the hidden
/// `task new --for-human` alias each write a ticket file and a row claimed by the human, with
/// one inbox note.
#[test]
fn for_human_todos_are_tickets_with_a_row_claimed_by_the_human_and_an_inbox_note() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let mut guard = DaemonGuard(serve_cmd.spawn().expect("spawn bridle serve"));
    wait_for_daemon(&mut guard.0, &tmp.path().join(".bridle/daemon.json"));

    let cases: [&[&str]; 2] = [
        &[
            "ticket",
            "new",
            "-k",
            "chore",
            "--for-human",
            "via ticket",
            "--priority",
            "high",
        ],
        &["task", "new", "-k", "chore", "--for-human", "via alias"],
    ];
    for args in cases {
        let (ok, out, err) = run_cli(&repo, &home, args);
        assert!(ok, "{args:?} failed: {err}");
        let rel = out.trim();
        assert!(
            repo.join(rel).is_file(),
            "no ticket file for {args:?}: {out}"
        );
    }

    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &["ticket", "list", "--claimed-by", "human", "--json"],
    );
    assert!(ok, "list failed: {err}");
    let rows: serde_json::Value = serde_json::from_str(&out).expect("rows json");
    let rows = rows.as_array().expect("array");
    assert_eq!(rows.len(), 2, "{out}");
    for r in rows {
        assert_eq!(r["claimed_by"], "human", "{r}");
        assert!(r["ticket"].is_string(), "row has no ticket: {r}");
    }

    let (ok, out, err) = run_cli(&repo, &home, &["inbox", "--json"]);
    assert!(ok, "inbox failed: {err}");
    assert_eq!(out.matches("bridle ticket done").count(), 2, "{out}");
}

#[test]
fn task_done_warns_for_agent_claimed_tasks_without_summary() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let workspace = tmp.path().to_path_buf();
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);

    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);

    // Create a regular task that is not claimed by a human
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &["task", "new", "--kind", "bug", "regular-task", "--json"],
    );
    assert!(ok, "task new failed: {err}");
    let task: serde_json::Value = serde_json::from_str(&out).expect("task json");
    let task_id = task["id"].as_str().expect("task id").to_string();

    // Create a commit to mark the task as done
    let commit_output = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo)
        .arg("rev-parse")
        .arg("HEAD")
        .output()
        .expect("get HEAD commit");
    let commit = String::from_utf8_lossy(&commit_output.stdout)
        .trim()
        .to_string();

    // Done the unclaimed task and check that a warning IS printed (since it wasn't claimed by human)
    let (ok, _out, err) = run_cli(
        &repo,
        &home,
        &["task", "done", &task_id, "--commit", &commit],
    );
    assert!(ok, "task done failed");
    assert!(
        err.contains("has no summary"),
        "unclaimed task should warn about missing summary; stderr: {err}"
    );
}

/// x56y: an agent runs with both `BRIDLE_URL` (its own daemon) and `BRIDLE_PROJECT` (that
/// daemon's project). `bridle send` must send locally, `--task` included; a different project
/// still goes the cross-project way (the outbox), and no `BRIDLE_PROJECT` is the plain send.
#[test]
fn send_with_an_agents_own_url_and_project_sends_locally() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let mut guard = DaemonGuard(serve_cmd.spawn().expect("spawn bridle serve"));
    let daemon_json = tmp.path().join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);
    let info: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&daemon_json).expect("daemon.json"))
            .expect("daemon.json parses");
    let url = info["url"].as_str().expect("url").to_string();
    let project = info["project"].as_str().expect("project").to_string();

    let (ok, out, err) = run_cli(&repo, &home, &["task", "new", "t", "-k", "chore", "--json"]);
    assert!(ok, "task new failed: {err}");
    let task: serde_json::Value = serde_json::from_str(&out).expect("task json");
    let task_id = task["id"].as_str().expect("task id").to_string();

    // The agent's environment: run from outside the workspace, so only the env finds the daemon.
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("mkdir");
    let (ok, out, err) = run_cli(&repo, &home, &["token", "create", "agent", "--json"]);
    assert!(ok, "token create failed: {err}");
    let created: serde_json::Value = serde_json::from_str(&out).expect("token json");
    let token = created["token"].as_str().expect("token secret").to_string();
    let send = |project_env: Option<&str>, args: &[&str]| {
        let mut cmd = Command::new(bridle_bin());
        cmd.args(args)
            .current_dir(&elsewhere)
            .env("BRIDLE_HOME", &home)
            .env("BRIDLE_URL", &url);
        strip_bridle_env_except_url(&mut cmd);
        if let Some(p) = project_env {
            cmd.env("BRIDLE_PROJECT", p);
        }
        cmd.env("BRIDLE_TOKEN", &token);
        let out = cmd.output().expect("run bridle");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };

    let (ok, _, err) = send(Some(&project), &["send", "human", "own", "--json"]);
    assert!(ok, "send with own project failed: {err}");
    let (ok, _, err) = send(
        Some(&project),
        &["send", "human", "own", "--task", &task_id, "--json"],
    );
    assert!(ok, "send --task with own project failed: {err}");
    let (ok, _, err) = send(None, &["send", "human", "bare", "--json"]);
    assert!(ok, "send without BRIDLE_PROJECT failed: {err}");

    // Another project: not a direct send (`--task` is refused for it, which only the
    // cross-project path does).
    let (ok, _, err) = send(
        Some("some-other-project"),
        &["send", "human", "x", "--task", &task_id],
    );
    assert!(!ok);
    assert!(
        err.contains("another project's daemon"),
        "expected the cross-project path: {err}"
    );
}

fn strip_bridle_env_except_url(cmd: &mut Command) {
    cmd.env_remove("CLAUDECODE")
        .env_remove("BRIDLE_TOKEN")
        .env_remove("BRIDLE_AGENT_ID")
        .env_remove("BRIDLE_AGENT_NAME")
        .env_remove("BRIDLE_PROJECT")
        .env_remove("BRIDLE_SENDER_PROJECT");
}

#[test]
fn messages_shows_own_bodies_and_headers_only_for_others() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let (ok, _, err) = run_cli(
        &repo,
        &home,
        &[
            "spawn", "worker", "--name", "w1", "--prompt", "hi", "--json",
        ],
    );
    assert!(ok, "spawn failed: {err}");
    wait_for_first_turn(&repo, &home);
    for (to, body) in [
        ("human", "for-the-human"),
        ("w1", "for-w1"),
        ("w1", "second-for-w1"),
    ] {
        let (ok, _, err) = run_cli(&repo, &home, &["send", to, body]);
        assert!(ok, "send failed: {err}");
    }
    let json = |args: &[&str]| -> Vec<serde_json::Value> {
        let (ok, out, err) = run_cli(&repo, &home, args);
        assert!(ok, "{args:?} failed: {err}");
        serde_json::from_str(&out).expect("messages json")
    };

    // Default scope is the caller's own, bodies included.
    let own = json(&["messages", "--json"]);
    assert_eq!(own.len(), 1, "{own:?}");
    assert_eq!(own[0]["body"], "for-the-human");
    assert_eq!(own[0]["sent_via"], "ui");

    // Another principal's: headers only, newest `--last N`.
    let others = json(&["messages", "--for", "w1", "--json"]);
    // The spawn prompt is a message too.
    assert_eq!(others.len(), 3, "{others:?}");
    assert!(others.iter().all(|m| m["body"].is_null()), "{others:?}");
    let last = json(&["messages", "--for", "w1", "--last", "1", "--json"]);
    assert_eq!(last.len(), 1);
    assert_eq!(last[0]["id"], others[2]["id"]);

    // A window that excludes everything, and a bad one.
    assert!(json(&["messages", "--for", "w1", "--since", "0s", "--json"]).is_empty());
    let (ok, _, _) = run_cli(&repo, &home, &["messages", "--since", "soon"]);
    assert!(!ok);
}

/// q8cs: `bridle ticket <x>` is the same handler as the hidden `bridle task <x>`, so the
/// `--json` output is identical and the state changes land the same.
#[test]
fn ticket_row_commands_match_the_hidden_task_alias() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());

    let (ok, out, err) = run_cli(&repo, &home, &["task", "new", "t", "-k", "chore", "--json"]);
    assert!(ok, "task new failed: {err}");
    let id = serde_json::from_str::<serde_json::Value>(&out).expect("task json")["id"]
        .as_str()
        .expect("id")
        .to_string();

    let (ok, via_task, err) = run_cli(&repo, &home, &["task", "list", "--json"]);
    assert!(ok, "task list failed: {err}");
    let (ok, via_ticket, err) = run_cli(&repo, &home, &["ticket", "list", "--json"]);
    assert!(ok, "ticket list failed: {err}");
    assert_eq!(via_task, via_ticket);
    assert!(via_ticket.contains(&id));

    let (ok, _, err) = run_cli(&repo, &home, &["task", "ready", &id]);
    assert!(ok, "ready failed: {err}");
    let (ok, _, err) = run_cli(&repo, &home, &["ticket", "plan", &id]);
    assert!(ok, "ticket plan failed: {err}");
    let (ok, shown, err) = run_cli(&repo, &home, &["task", "show", &id, "--json"]);
    assert!(ok, "task show failed: {err}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&shown).expect("json")["state"],
        "planned"
    );
    let (ok, found, err) = run_cli(&repo, &home, &["ticket", "search", "t", "--json"]);
    assert!(ok, "ticket search failed: {err}");
    let (_, found_task, _) = run_cli(&repo, &home, &["task", "search", "t", "--json"]);
    assert_eq!(found, found_task);

    // `task` is hidden from the top-level help; `ticket` shows the row commands.
    let (_, help, _) = run_cli(&repo, &home, &["--help"]);
    assert!(!help.lines().any(|l| l.trim_start().starts_with("task ")));
    let (_, help, _) = run_cli(&repo, &home, &["ticket", "--help"]);
    assert!(help.contains("claim") && help.contains("list") && help.contains("summary"));
}

/// w8jm: `ticket ready` files the row of a ticket file that has none, and a dropped duplicate
/// row does not stop it.
#[test]
fn ticket_ready_makes_a_missing_row_and_skips_dropped_ones() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let dir = repo.join("docs/tickets/open");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = "---\nid: zz9q\ntitle: Old one\nkind: chore\ncreated: 2026-01-01\nrepos: []\nchanges: []\nspecs: []\nblocked_by: []\nrelated: []\n---\n\n## The ask\n\nDo it.\n";
    std::fs::write(dir.join("old-one-zz9q.md"), file).expect("write ticket");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.email=t@example.com", "-c", "user.name=T"])
            .args(args)
            .output()
            .expect("git");
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "ticket"]);

    let (ok, out, err) = run_cli(&repo, &home, &["ticket", "ready", "zz9q"]);
    assert!(ok, "ready failed: {err}");
    let id = out.trim().to_string();
    let (ok, shown, err) = run_cli(&repo, &home, &["task", "show", &id, "--json"]);
    assert!(ok, "show failed: {err}");
    let v: serde_json::Value = serde_json::from_str(&shown).expect("json");
    assert_eq!(v["state"], "open");
    assert_eq!(v["ticket"], "zz9q");
    assert_eq!(v["title"], "Old one");

    // A qualified `ticket` is stripped to the bare one; a dropped twin does not shadow it.
    let (ok, dup, err) = run_cli(
        &repo,
        &home,
        &["task", "new", "dup", "-k", "chore", "--json"],
    );
    assert!(ok, "task new failed: {err}");
    let dup_id = serde_json::from_str::<serde_json::Value>(&dup).expect("json")["id"]
        .as_str()
        .expect("id")
        .to_string();
    let (ok, _, err) = run_cli(&repo, &home, &["task", "drop", &dup_id, "--reason", "dup"]);
    assert!(ok, "drop failed: {err}");
    let (ok, _, err) = run_cli(&repo, &home, &["ticket", "ready", "zz9q"]);
    assert!(ok || err.contains("not pending"), "unexpected: {err}");
}

/// `pair-mint --direct` must not leave the holder with no token when the mint fails: the
/// visitor token an earlier pair made is revoked only after the direct one exists (br-r8jf).
#[test]
fn a_failed_direct_pair_mint_keeps_the_visitor_token() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let home = tmp.path().join("home");

    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let mut guard = DaemonGuard(serve_cmd.spawn().expect("spawn bridle serve"));
    wait_for_daemon(&mut guard.0, &tmp.path().join(".bridle/daemon.json"));

    let (ok, _, err) = run_cli(
        &repo,
        &home,
        &["token", "pair-mint", "orchestrator", "--for", "m1"],
    );
    assert!(ok, "visitor mint failed: {err}");
    // The home project does not exist, so the daemon refuses the direct mint.
    let (ok, _, _) = run_cli(
        &repo,
        &home,
        &[
            "token",
            "pair-mint",
            "orchestrator",
            "--for",
            "m1",
            "--home",
            "no-such-project",
            "--direct",
        ],
    );
    assert!(!ok, "the direct mint should have failed");

    let (ok, out, err) = run_cli(&repo, &home, &["token", "list", "--json"]);
    assert!(ok, "token list failed: {err}");
    let tokens: serde_json::Value = serde_json::from_str(&out).expect("token list json");
    let visitor = tokens
        .as_array()
        .expect("array")
        .iter()
        .find(|t| {
            t["principal"]
                .as_str()
                .is_some_and(|p| p.contains("orchestrator@m1"))
        })
        .expect("visitor token listed");
    assert_eq!(visitor["revoked"], false, "{visitor}");
}

/// `ticket new --version 2 --claim` writes `claimed_by` in the frontmatter and leaves the
/// `pending` row unclaimed (br-r965).
#[test]
fn version_2_claim_is_a_frontmatter_line_not_a_row_claim() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let (ok, out, err) = run_cli(
        &repo,
        &home,
        &[
            "ticket",
            "new",
            "-k",
            "feature",
            "--version",
            "2",
            "--claim",
            "staged",
        ],
    );
    assert!(ok, "ticket new failed: {err}");
    let text = std::fs::read_to_string(repo.join(out.trim())).expect("ticket file");
    assert!(text.contains("\nclaimed_by: "), "{text}");
    let (ok, out, err) = run_cli(&repo, &home, &["task", "list", "--json"]);
    assert!(ok, "list failed: {err}");
    let rows: serde_json::Value = serde_json::from_str(&out).expect("rows json");
    let row = &rows.as_array().expect("array")[0];
    assert_eq!(row["state"], "pending", "{row}");
    assert!(row["claimed_by"].is_null(), "{row}");
}

/// br-5gxp: through the real CLI, a bare `--reply-to` reaches the referenced message's sender
/// (here the human, as a local principal). The visitor and forwarded-sender routes are covered
/// at the daemon in outbox_test.rs (they need two daemons).
#[test]
fn bare_reply_to_a_local_sender_is_routed_by_the_daemon() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let (ok, out, err) = run_cli(&repo, &home, &["send", "human", "hello", "--json"]);
    assert!(ok, "send failed: {err}");
    let msgs: serde_json::Value = serde_json::from_str(&out).expect("json");
    let id = msgs[0]["id"].as_str().expect("id").to_string();
    let (ok, out, err) = run_cli(&repo, &home, &["send", "--reply-to", &id, "back", "--json"]);
    assert!(ok, "bare reply failed: {out} {err}");
    let reply: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(reply[0]["to"], "human");
    assert_eq!(reply[0]["reply_to"], id.as_str());
}

/// br-5gxp: a daemon older than br-eupm answers a bare reply with "`to` is required" and never
/// routes it. The CLI says so, naming both versions and the command that works.
#[test]
fn bare_reply_to_an_old_daemon_fails_naming_both_versions_and_the_fix() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let server = std::thread::spawn(move || {
        // Answers until the CLI has gone quiet: it makes a handful of requests.
        listener.set_nonblocking(false).expect("blocking");
        for stream in listener.incoming() {
            let mut stream = stream.expect("accept");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("timeout");
            let mut buf = [0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let line = req.lines().next().unwrap_or("").to_string();
            let (status, body) = if line.starts_with("POST /v1/messages") {
                (
                    "400 Bad Request",
                    r#"{"error":{"code":"bad_request","message":"`to` is required"}}"#,
                )
            } else if line.starts_with("GET /v1/health") {
                ("200 OK", r#"{"ok":true,"version":"0.0.1","agent_count":0}"#)
            } else if line == "STOP" {
                break;
            } else {
                ("404 Not Found", "")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut cmd = Command::new(bridle_bin());
    cmd.args(["send", "--reply-to", "m-0001", "back"])
        .current_dir(tmp.path())
        .env("BRIDLE_HOME", tmp.path().join("home"));
    strip_bridle_env(&mut cmd);
    cmd.env("BRIDLE_URL", &url).env("BRIDLE_TOKEN", "t");
    let out = cmd.output().expect("run bridle");
    // Unblock the server loop.
    if let Ok(mut s) = std::net::TcpStream::connect(url.trim_start_matches("http://")) {
        let _ = s.write_all(b"STOP\r\n\r\n");
    }
    server.join().expect("server");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "expected failure: {err}");
    assert!(err.contains("version 0.0.1"), "daemon version: {err}");
    assert!(
        err.contains(env!("CARGO_PKG_VERSION")),
        "cli version: {err}"
    );
    assert!(
        err.contains("bridle send <sender> --reply-to m-0001"),
        "working command: {err}"
    );
}

/// br-gdv7: an agent session sees no registry, only `$BRIDLE_URL`; `daemon list` and
/// `migrate --dry-run` must still reach the daemon the way `status` does.
#[test]
fn daemon_list_and_migrate_find_the_daemon_by_bridle_url_without_a_registry() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("ws/repo");
    init_repo(&repo);
    let workspace = tmp.path().join("ws");
    let home = tmp.path().join("home");
    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .arg("serve")
        .arg("--repo")
        .arg(&repo)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let mut guard = DaemonGuard(serve_cmd.spawn().expect("spawn bridle serve"));
    let daemon_json = workspace.join(".bridle/daemon.json");
    wait_for_daemon(&mut guard.0, &daemon_json);
    let info: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&daemon_json).expect("daemon.json")).expect("json");
    let url = info["url"].as_str().expect("url").to_string();
    let project = info["project"].as_str().expect("project").to_string();
    // This test's own throwaway daemon's token, as an agent session gets in $BRIDLE_TOKEN.
    let token = std::fs::read_to_string(workspace.join(".bridle/tokens/human"))
        .expect("human token")
        .trim()
        .to_string();

    // A second repo outside the workspace and an empty, different BRIDLE_HOME: no registry, no walk.
    let other = tmp.path().join("other");
    init_repo(&other);
    std::fs::create_dir_all(other.join(".bridle")).expect("mkdir .bridle");
    let empty_home = tmp.path().join("empty-home");
    let run = |args: &[&str]| {
        let mut cmd = Command::new(bridle_bin());
        cmd.args(args)
            .current_dir(&other)
            .env("BRIDLE_HOME", &empty_home);
        strip_bridle_env(&mut cmd);
        cmd.env("BRIDLE_URL", &url)
            .env("BRIDLE_TOKEN", &token)
            .env("BRIDLE_PROJECT", &project);
        cmd.output().expect("run bridle")
    };
    let out = run(&["daemons", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: serde_json::Value = serde_json::from_slice(&out.stdout).expect("rows");
    assert_eq!(rows.as_array().map(Vec::len), Some(1), "rows: {rows}");
    assert_eq!(rows[0]["url"], url.as_str());

    // The repo is on a protected main, so the run may still refuse; only the lookup is under test.
    let out = run(&["migrate", "--dry-run"]);
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("no running daemon registered"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// br-b2rx: the registry entry is written before `daemon.json`, so a daemon seen to be up is
/// already found by `--project`. Shown by making the registry unwritable.
#[test]
fn daemon_json_is_not_published_before_the_registry_entry() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(home.join("daemons"), "not a directory").expect("block the registry");
    let repo = tmp.path().join("ws").join("repo");
    init_repo(&repo);
    let mut cmd = Command::new(bridle_bin());
    cmd.args(["serve", "--listen", "127.0.0.1:0", "--repo"])
        .arg(&repo)
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    strip_bridle_env(&mut cmd);
    let out = cmd.output().expect("run bridle serve");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{err}");
    assert!(err.contains("writing registry entry"), "{err}");
    assert!(!tmp.path().join("ws/.bridle/daemon.json").exists());
}

/// br-5akm: a typed `--project` beats an inherited `$BRIDLE_URL`; the URL's daemon is never
/// filed on by default, and its token never goes to the other one.
#[test]
fn a_typed_project_beats_an_inherited_bridle_url() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let empty_home = tmp.path().join("agent-home");
    let start = |name: &str| {
        let repo = tmp.path().join(name).join(name);
        init_repo(&repo);
        let mut cmd = Command::new(bridle_bin());
        cmd.args(["serve", "--listen", "127.0.0.1:0", "--repo"])
            .arg(&repo)
            .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
            .env("BRIDLE_HOME", &home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        strip_bridle_env(&mut cmd);
        let mut guard = DaemonGuard(cmd.spawn().expect("spawn bridle serve"));
        let daemon_json = tmp.path().join(name).join(".bridle/daemon.json");
        wait_for_daemon(&mut guard.0, &daemon_json);
        let info: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&daemon_json).expect("daemon.json"))
                .expect("daemon.json parses");
        let url = info["url"].as_str().expect("url").to_string();
        (repo, url, guard)
    };
    let (alpha, alpha_url, _a) = start("alpha");
    let (beta, _, _b) = start("beta");

    let (ok, out, err) = run_cli(&alpha, &home, &["token", "create", "agent", "--print"]);
    assert!(ok, "token create failed: {err}");
    let token = out
        .split_whitespace()
        .find(|w| w.len() == 64)
        .expect("token secret")
        .to_string();

    // An agent's environment on alpha, outside any workspace.
    let run = |home: &Path, extra: &[(&str, &str)], args: &[&str]| {
        let mut cmd = Command::new(bridle_bin());
        cmd.args(args).current_dir(tmp.path());
        strip_bridle_env(&mut cmd);
        cmd.env_remove("BRIDLE_AS")
            .env("BRIDLE_HOME", home)
            .env("BRIDLE_URL", &alpha_url)
            .env("BRIDLE_TOKEN", &token)
            .envs(extra.iter().copied());
        let out = cmd.output().expect("run bridle");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let submit = |home: &Path, extra: &[(&str, &str)], project: &str, title: &str| {
        run(
            home,
            extra,
            &["ticket", "submit", "--project", project, "-k", "bug", title],
        )
    };
    let titles = |repo: &Path| {
        let (ok, out, err) = run_cli(repo, &home, &["task", "list", "--json"]);
        assert!(ok, "task list failed: {err}");
        out
    };

    // The human: beta's own token file, even with BRIDLE_PROJECT naming alpha.
    let (ok, err) = submit(&home, &[("BRIDLE_PROJECT", "alpha")], "beta", "by-human");
    assert!(ok, "submit to beta failed: {err}");
    assert!(titles(&beta).contains("by-human"));
    assert!(!titles(&alpha).contains("by-human"));

    // Inside Claude Code with no credential for beta: alpha forwards (br-vrrc). With no peer
    // tokens it can't, and says so; nothing is filed anywhere.
    let claude = [("CLAUDECODE", "1")];
    let (ok, err) = submit(&home, &claude, "beta", "no-peer");
    assert!(!ok);
    assert!(err.contains("could not submit to 'beta'"), "{err}");
    assert!(err.contains("no peer token"), "{err}");
    for repo in [&alpha, &beta] {
        assert!(!titles(repo).contains("no-peer"));
    }

    // Paired both ways, from an agent's home with no registry or credential of its own: filed
    // on beta, labelled with the real submitter.
    for (repo, project) in [(&alpha, "alpha"), (&beta, "beta")] {
        let (ok, out, err) = run_cli(
            repo,
            &home,
            &["token", "create", "--peer", "local", "--print"],
        );
        assert!(ok, "peer token failed: {err}");
        let peer = out
            .split_whitespace()
            .find(|w| w.len() == 64)
            .expect("peer secret");
        bridle_api::discovery::store_credential(
            &home.join("credentials.toml"),
            "peer",
            project,
            peer,
        )
        .expect("store peer token");
    }
    let (ok, err) = submit(&empty_home, &claude, "beta", "forwarded");
    assert!(ok, "forwarded submit failed: {err}");
    assert!(!titles(&alpha).contains("forwarded"));
    let listed = titles(&beta);
    assert!(listed.contains("forwarded"), "{listed}");
    assert!(
        listed.contains("submitted by external:agent@alpha"),
        "{listed}"
    );

    // A project nobody knows: refused, saying so.
    let (ok, err) = submit(&empty_home, &claude, "gamma", "nowhere");
    assert!(!ok);
    assert!(err.contains("no daemon known for project 'gamma'"), "{err}");
    assert!(!titles(&alpha).contains("nowhere"));

    // Naming the URL's own project still works with only the URL and token.
    let (ok, err) = submit(&empty_home, &claude, "alpha", "own-project");
    assert!(ok, "submit to own project failed: {err}");
    assert!(titles(&alpha).contains("own-project"));

    // $BRIDLE_PROJECT alone does not move a command off $BRIDLE_URL.
    let (ok, err) = run(
        &home,
        &[("BRIDLE_PROJECT", "beta")],
        &["ticket", "submit", "-k", "bug", "env-only"],
    );
    assert!(ok, "env-only submit failed: {err}");
    assert!(titles(&alpha).contains("env-only"));
}

/// `run_cli` as an external principal whose own daemon is `own`, from outside any workspace.
fn run_as(root: &Path, home: &Path, who: &str, own: &str, args: &[&str]) -> (bool, String, String) {
    let mut cmd = Command::new(bridle_bin());
    cmd.args(args).current_dir(root).env("BRIDLE_HOME", home);
    strip_bridle_env(&mut cmd);
    cmd.env_remove("BRIDLE_ADVISOR_NAME")
        .env("BRIDLE_AS", who)
        .env("BRIDLE_PROJECT", own);
    let out = cmd.output().expect("run bridle");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn inbox_of(root: &Path, home: &Path, who: &str, project: &str) -> Vec<serde_json::Value> {
    let (ok, out, err) = run_as(root, home, who, project, &["inbox", "--all", "--json"]);
    assert!(ok, "inbox: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("inbox json");
    v["messages"].as_array().expect("messages").clone()
}

/// br-n8eg: two daemons whose message ids collide. A reply to forwarded mail reaches its sender
/// with or without `--project`; a `--project` the sender is not on is refused.
#[test]
fn reply_to_resolves_the_id_where_it_arrived_not_on_the_named_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(
        home.join("config.toml"),
        "[machine]\nname = \"m1\"\nhome_project = \"alpha\"\n",
    )
    .expect("config");

    let serve = |dir: &str| {
        let ws = root.join(dir);
        let repo = ws.join(dir);
        init_repo(&repo);
        let mut cmd = Command::new(bridle_bin());
        cmd.args(["serve", "--listen", "127.0.0.1:0", "--repo"])
            .arg(&repo)
            .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
            .env("BRIDLE_HOME", &home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        strip_bridle_env(&mut cmd);
        let mut guard = DaemonGuard(cmd.spawn().expect("spawn bridle serve"));
        wait_for_daemon(&mut guard.0, &ws.join(".bridle/daemon.json"));
        (guard, repo)
    };
    let (_a, repo_a) = serve("alpha");
    let (_b, repo_b) = serve("beta");

    let human = |repo: &Path, args: &[&str]| {
        let (ok, out, err) = run_cli(repo, &home, args);
        assert!(ok, "{args:?}: {out} {err}");
        out
    };
    for (repo, project, who) in [
        (&repo_a, "alpha", "orchestrator"),
        (&repo_b, "beta", "aide"),
    ] {
        human(repo, &["token", "create", who]);
        let out = human(repo, &["token", "create", "--peer", "m1", "--json"]);
        let v: serde_json::Value = serde_json::from_str(&out).expect("peer json");
        bridle_api::discovery::store_credential(
            &home.join("credentials.toml"),
            "peer",
            project,
            v["token"].as_str().expect("token"),
        )
        .expect("peer credential");
    }
    // beta's own m-0001, which has nothing to do with alpha's.
    human(&repo_b, &["send", "human", "decoy"]);

    let (ok, _, err) = run_as(
        root,
        &home,
        "aide",
        "beta",
        &[
            "--project",
            "alpha",
            "send",
            "external:orchestrator",
            "question",
        ],
    );
    assert!(ok, "forward: {err}");
    let original = wait_until("the forwarded question", || {
        inbox_of(root, &home, "orchestrator", "alpha").pop()
    });
    let id = original["id"].as_str().expect("id").to_string();
    assert_eq!(id, "m-0001", "the ids must collide");

    // br-rvqg: the sender is named with its project, and the id names the daemon holding it.
    assert_eq!(original["from_address"], "aide@beta", "{original}");
    assert_eq!(original["reply_id"], "m-0001@alpha", "{original}");

    let orch = |args: &[&str]| run_as(root, &home, "orchestrator", "alpha", args);
    for args in [
        vec!["send", "--reply-to", "m-0001@alpha", "qualified"],
        vec!["send", "--reply-to", &id, "bare"],
        vec!["--project", "beta", "send", "--reply-to", &id, "named"],
        vec![
            "--project",
            "beta",
            "send",
            "external:aide",
            "--reply-to",
            &id,
            "explicit",
        ],
    ] {
        let (ok, out, err) = orch(&args);
        assert!(ok, "{args:?}: {out} {err}");
    }
    let mut got = wait_until("the replies on beta", || {
        let got = inbox_of(root, &home, "aide", "beta");
        (got.len() >= 4).then_some(got)
    });
    got.sort_by_key(|m| m["body"].as_str().map(str::to_string));
    let bodies: Vec<_> = got.iter().filter_map(|m| m["body"].as_str()).collect();
    assert_eq!(bodies, ["bare", "explicit", "named", "qualified"]);

    // alpha's own message, whose id beta also has: `--project beta` must not pick beta's.
    human(&repo_b, &["send", "human", "decoy two"]);
    let out = human(
        &repo_a,
        &["send", "external:orchestrator", "local", "--json"],
    );
    let sent: serde_json::Value = serde_json::from_str(&out).expect("json");
    let local = sent[0]["id"].as_str().expect("id").to_string();
    for args in [
        vec!["--project", "beta", "send", "--reply-to", &local, "wrong"],
        vec![
            "--project",
            "beta",
            "send",
            "external:aide",
            "--reply-to",
            &local,
            "wrong",
        ],
    ] {
        let (ok, out, err) = orch(&args);
        assert!(!ok, "{args:?} should be refused: {out}");
        assert!(
            err.contains(&format!("bridle send --reply-to {local}")),
            "{err}"
        );
    }
    let (ok, out, _) = orch(&["--project", "beta", "send", "--reply-to", "m-9999", "wrong"]);
    assert!(!ok, "unknown id: {out}");
    assert_eq!(inbox_of(root, &home, "aide", "beta").len(), 4);
    let all = human(&repo_b, &["inbox", "--all", "--json"]);
    assert!(!all.contains("wrong"), "{all}");
}

/// br-sz22: the send says nobody is waiting, and the Stop hook reminds a session that ends its
/// turn with no wake open, but not one that has one or ran `--stop`.
#[test]
fn a_missing_waiter_shows_in_the_send_and_in_the_stop_hook() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_guard, repo, home) = start_daemon(tmp.path());
    let (ok, _, err) = run_cli(&repo, &home, &["token", "create", "advisor"]);
    assert!(ok, "token create failed: {err}");

    let (ok, out, err) = run_cli(&repo, &home, &["send", "external:advisor", "hi"]);
    assert!(ok, "send failed: {err}");
    assert!(out.contains("no waiter open for external:advisor"), "{out}");

    let as_session = |args: &[&str]| {
        let mut cmd = Command::new(bridle_bin());
        cmd.args(args)
            .current_dir(&repo)
            .env("BRIDLE_HOME", &home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        strip_bridle_env(&mut cmd);
        cmd.env_remove("BRIDLE_ADVISOR_NAME")
            .env("BRIDLE_AS", "advisor")
            .env("BRIDLE_SESSION_PID", "4242");
        cmd
    };
    let hook = || {
        let out = as_session(&["hook", "waiter-check"])
            .output()
            .expect("run hook");
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(hook().contains("bridle agent wake external:advisor"));

    // Read the message first, so the wait stays open.
    let out = as_session(&["inbox"]).output().expect("inbox");
    assert!(out.status.success());
    let mut waiter = as_session(&["agent", "wake", "external:advisor"])
        .spawn()
        .expect("spawn wake");
    wait_until("the hook to see the wait", || {
        hook().is_empty().then_some(())
    });

    let out = as_session(&["agent", "wake", "--stop"])
        .output()
        .expect("stop");
    assert!(out.status.success());
    waiter.wait().expect("the stopped wake exits");
    assert!(hook().is_empty());
}

/// br-jehw: `--project` from another project's checkout takes that project's prefix, daemon and
/// clone, never the cwd's.
#[test]
fn ticket_commands_with_project_act_on_that_projects_clone() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    // Project `other`: a real daemon with prefix `tw`.
    let workspace = tmp.path().join("ws-other");
    let other = workspace.join("other");
    init_repo(&other);
    std::fs::create_dir_all(other.join(".bridle")).expect("mkdir");
    std::fs::write(
        other.join(".bridle/config.toml"),
        "[tasks]\nprefix = \"tw\"\n",
    )
    .expect("config");
    for (key, value) in [("user.email", "test@example.com"), ("user.name", "Test")] {
        let status = Command::new("git")
            .args(["config", key, value])
            .current_dir(&other)
            .status()
            .expect("git config");
        assert!(status.success());
    }
    let mut serve_cmd = Command::new(bridle_bin());
    serve_cmd
        .args(["serve", "--listen", "127.0.0.1:0", "--repo"])
        .arg(&other)
        .arg("--workspace")
        .arg(&workspace)
        .env("BRIDLE_CLAUDE_BIN", fake_claude_path())
        .env("BRIDLE_HOME", &home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    strip_bridle_env(&mut serve_cmd);
    let child = serve_cmd.spawn().expect("spawn bridle serve");
    let mut guard = DaemonGuard(child);
    wait_for_daemon(&mut guard.0, &workspace.join(".bridle/daemon.json"));

    // The checkout the commands run in: project `here`, prefix `br`, no daemon needed.
    let here_ws = tmp.path().join("ws-here");
    let here = here_ws.join("clone");
    init_repo(&here);
    std::fs::create_dir_all(here.join(".bridle")).expect("mkdir");
    std::fs::write(
        here.join(".bridle/config.toml"),
        "[tasks]\nprefix = \"br\"\n",
    )
    .expect("config");
    std::fs::create_dir_all(here_ws.join(".bridle")).expect("mkdir");
    std::fs::write(
        here_ws.join(".bridle/daemon.json"),
        format!(
            r#"{{"project":"here","workspace":"{}","repo":"{}","url":"http://127.0.0.1:1","pid":1,"started_at":"2026-01-01T00:00:00Z","version":""}}"#,
            here_ws.display(),
            here.display()
        ),
    )
    .expect("daemon.json");

    // The token `other`'s daemon gave its human, presented from outside its workspace.
    let token = std::fs::read_to_string(workspace.join(".bridle/tokens/human"))
        .expect("human token")
        .trim()
        .to_string();
    let from_here = |args: &[&str]| {
        let mut full = vec!["--project", "other", "--token", &token];
        full.extend_from_slice(args);
        let (ok, out, err) = run_cli(&here, &home, &full);
        assert!(ok, "{args:?} failed: {err}");
        out
    };

    let (ok, out, err) = run_cli(
        &other,
        &home,
        &["ticket", "new", "-k", "chore", "a thing", "--body", "do it"],
    );
    assert!(ok, "ticket new failed: {err}");
    let rel = out.trim().to_string();
    let id = rel
        .trim_end_matches(".md")
        .rsplit('-')
        .next()
        .expect("id")
        .to_string();
    let id = format!("tw-{id}");

    from_here(&["ticket", "comment", &id, "from next door"]);
    from_here(&["ticket", "ask", &id, "which one?"]);
    let shown = from_here(&["ticket", "show", &id]);
    assert!(
        shown.contains("do it"),
        "file from the target clone: {shown}"
    );
    assert!(shown.contains("from next door"), "{shown}");
    assert!(shown.contains("which one?"), "{shown}");
    from_here(&["ticket", "answer", &id, "that one"]);
    assert_eq!(from_here(&["ticket", "ready", &id]).trim(), id);
    assert!(!here.join("docs").exists(), "nothing written in the cwd");
}
