//! `bridle agent status` against a real daemon, with a fake Claude Code session record. The
//! process behind the record is a `sleep` recorded as the orchestrator.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run(program: &str, cwd: &Path, args: &[&str]) {
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "{program} {args:?}");
}

fn bridle(cwd: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bridle"));
    cmd.current_dir(cwd).env("BRIDLE_HOME", home);
    for var in [
        "CLAUDECODE",
        "BRIDLE_URL",
        "BRIDLE_TOKEN",
        "BRIDLE_AGENT_ID",
        "BRIDLE_AGENT_NAME",
        "BRIDLE_PROJECT",
    ] {
        cmd.env_remove(var);
    }
    cmd
}

#[test]
fn status_reads_the_claude_session_record() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let home = tmp.path().join("home");
    let claude = tmp.path().join("claude");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(claude.join("sessions")).unwrap();
    run("git", &repo, &["init", "-q", "-b", "main"]);
    run("git", &repo, &["config", "user.email", "t@example.com"]);
    run("git", &repo, &["config", "user.name", "t"]);
    run(
        "git",
        &repo,
        &["commit", "-q", "--allow-empty", "-m", "init"],
    );

    let mut serve = bridle(&repo, &home);
    serve
        .args(["serve", "--listen", "127.0.0.1:0", "--repo"])
        .arg(&repo)
        .env("CLAUDE_CONFIG_DIR", &claude)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    let _daemon = Guard(serve.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(180);
    while !bridle(&repo, &home)
        .arg("status")
        .output()
        .unwrap()
        .status
        .success()
    {
        assert!(Instant::now() < deadline, "daemon never came up");
        std::thread::sleep(Duration::from_millis(100));
    }

    let sleeper = Guard(Command::new("sleep").arg("600").spawn().unwrap());
    let pid = sleeper.0.id() as i32;
    let epoch = bridle_daemon::containment::start_epoch(pid).unwrap();
    fs::write(
        home.join("orchestrator.pid"),
        format!("{pid} @{epoch} {epoch}\n"),
    )
    .unwrap();
    let record = |body: &str| {
        fs::write(
            claude.join("sessions").join(format!("{pid}.json")),
            format!(r#"{{"pid":{pid},"sessionId":"s-1","cwd":"/x",{body}}}"#),
        )
        .unwrap();
    };
    let status = |args: &[&str]| {
        let out = bridle(&repo, &home)
            .args(["agent", "status"])
            .args(args)
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };

    record(r#""status":"waiting","waitingFor":"permission prompt""#);
    let (ok, out) = status(&["orchestrator"]);
    assert!(ok && out.starts_with("stuck: permission prompt\n"), "{out}");
    let (ok, out) = status(&[]);
    assert!(ok && out.contains("stuck: permission prompt"), "{out}");

    record(r#""status":"busy""#);
    let (_, out) = status(&["external:orchestrator"]);
    assert!(out.starts_with("working\n"), "{out}");

    fs::remove_file(claude.join("sessions").join(format!("{pid}.json"))).unwrap();
    let (_, out) = status(&["orchestrator"]);
    assert!(out.starts_with("unknown: no Claude Code session"), "{out}");

    assert!(!status(&["nobody"]).0);
}
