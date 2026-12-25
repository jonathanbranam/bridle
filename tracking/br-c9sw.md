+++
id = "br-c9sw"
title = "Flaky test: an open waiter is sometimes reported as no waiter (macOS CI)"
kind = "bug"
state = "claimed"
created_at = "2026-12-25T02:25:52.751Z"
updated_at = "2026-12-25T05:29:46.418461Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:flake-c9sw",
]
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
