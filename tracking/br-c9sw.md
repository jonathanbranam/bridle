+++
id = "br-c9sw"
title = "Flaky test: an open waiter is sometimes reported as no waiter (macOS CI)"
kind = "bug"
state = "integrated"
created_at = "2026-12-25T02:25:52.751Z"
updated_at = "2026-12-25T05:33:11.124359Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:flake-c9sw",
]
branch = "bridle/flake-c9sw"
commit = "ac84ee49620657780ddf6b2be9eaaf568e330bfb"
summary = """Root cause: a daemon race, not a test bug. The send path (local and peer-forwarded, crates/bridle-daemon/src/server.rs) sent the message, which wakes an open waiter, and only then checked whether a waiter was open. A woken waiter could close first, so the sender was told "no waiter open" about a message just taken. Fix: is_unwaited now takes the sender and target and runs before send_from in both paths. Test unchanged. Reproduced with a temporary 300 ms delay after the send (same assertion as CI); with the fix the file's 6 tests passed with the delay still in. Loop of 50 under load: 50/50."""
ticket = "c9sw"
+++

docs/tickets/open/flaky-open-waiter-c9sw.md

submitted by external:orchestrator

`an_open_waiter_means_no_note_in_the_send_or_later` (crates/bridle-daemon/tests/unwaited_mail_test.rs:137) failed once on CI, macos-latest, run 51708135473 on 219a9cb2 (2026-12-25 02:25 UTC); the other 2129 tests passed.

    assertion `left == right` failed
      left: Some("no waiter open for aide@alpha: not read yet")
     right: None

Likely cause, not proven: the send wakes the open waiter, which closes at once; on a slow machine the "no waiter open" check runs after that. If so, a real sender can also be told "no waiter open" about a message that was just taken.

Build: check the order in the send path first. If the note is decided after the waiter is woken, decide it before (that fixes the daemon and the test); otherwise fix the test. Out of scope: other timing tests.

Check: the test passes in a loop of 50 under load. Model: Sonnet. Priority: normal, after the features in the queue.

## Thread

### note · external:orchestrator · 2026-12-25T02:25:52.753Z · project=dalek-home
submitted by external:orchestrator

### note · external:orchestrator · 2026-12-25T02:45:47.021Z · project=dalek-home
readied by external:orchestrator

### note · agent:flake-c9sw · 2026-12-25T05:29:46.418Z
handoff: root cause fixed and committed (f7b8e358); loop 50/50 under load; 'just check' is running in the background, keeping the claim until it finishes.

### note · agent:flake-c9sw · 2026-12-25T05:32:49.347Z
built: f7b8e358 (branch bridle/flake-c9sw)

### note · agent:manager-12 · 2026-12-25T05:32:54.844Z
integrated: ac84ee49620657780ddf6b2be9eaaf568e330bfb (branch bridle/flake-c9sw)

### note · agent:manager-12 · 2026-12-25T05:32:55.065Z
ticket file moved to docs/tickets/resolved/flaky-open-waiter-c9sw.md

### note · agent:manager-12 · 2026-12-25T05:33:11.124Z
cleanup: removed agent flake-c9sw, origin branch bridle/flake-c9sw, branch bridle/flake-c9sw
