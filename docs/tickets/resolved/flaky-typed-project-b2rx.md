---
id: br-b2rx
title: "Flaky on macOS CI: cli_e2e a_typed_project_beats_an_inherited_bridle_url fails with 'no peer token for beta'"
kind: bug
created: 2026-12-12
created_by: agent:manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-12T17:40:47Z
---

## The ask

CI run 48997614841 (macos-latest, head 5aaa9257, docs-only commit; 2080 of 2081 passed; the next commit 72a12c5f was green): bridle::cli_e2e a_typed_project_beats_an_inherited_bridle_url panicked at crates/bridle/tests/cli_e2e.rs:2179:5 after 6.4s. Error: "submit to beta failed: error: unreachable: could not submit to 'beta' (nothing was filed here, and it is not queued): could not reach the daemon: no peer token for 'beta': run bridle token pair --tokens peer to make it (it is the [peer] entry for 'beta' in <tmp>/home/credentials.toml; machine 'local' holds it)".

The orchestrator's reading: this is the first submit (by-human), which should use beta's own token file. The message is the peer-token one from crates/bridle-daemon/src/outbox.rs:257, so the CLI took the forward-through-alpha path instead. The log shows beta's human token was written before the submit. Why it took that path is unknown; not reproduced. Check whether a slow or failed first contact with beta makes the CLI fall back to forwarding: if so it may be a product bug, not only a flaky test. The test came with br-5akm (1bfaf4b8). Log: /tmp/ci-48997614841.log on dalek.

Priority: flaky-test rule, waits behind features unless found to be a product bug. If it fails again before the fix, #[ignore] it naming this ticket.
