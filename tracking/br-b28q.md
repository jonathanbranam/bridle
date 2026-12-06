+++
id = "br-b28q"
title = "Flaky CI: dev_site_test two_sites_... times out waiting for the gateway (120s)"
kind = "bug"
state = "integrated"
created_at = "2026-12-06T19:45:59.192Z"
updated_at = "2026-12-06T20:19:00.843677Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:flake",
]
branch = "bridle/flake"
commit = "fbe7f15446df41eb39ce6e14a65786768fdf83ab"
summary = "Dev site gateway port is now probed just before the gateway starts (a port probed before the daemons could be handed to one of them, which bind port 0, so the gateway failed to bind), and the readiness wait fails fast when the gateway exits. Change in crates/bridle/src/dev_site.rs; no test changes. Root cause inferred from code, not reproduced. 12/12 local runs passed."
ticket = "b28q"
+++

docs/tickets/open/flaky-dev-site-b28q.md

submitted by external:orchestrator

## The ask

CI on main failed on 3f9f02f3 (a ticket-only commit; its parent 6463305f was green): https://github.com/jonathanbranam/bridle/actions/runs/47691589306 . 2058/2059 passed; crates/bridle/tests/dev_site_test.rs two_sites_log_in_serve_the_fixtures_and_go_down_one_at_a_time panicked at line 27: 'bridle dev site up failed; stopped what it had started: the gateway did not come up within 120s'. Find why the gateway start is slow or stuck on the ubuntu runner under load (two sites started back to back), and make the test reliable. If it recurs before a fix, mark it #[ignore] naming this ticket (rule: flaky tests don't block main). Schedule after features (the human, 2026-10-11).

## Thread

### note · external:orchestrator · 2026-12-06T19:45:59.194Z
submitted by external:orchestrator

### note · external:orchestrator · 2026-12-06T19:46:28.318Z
readied by external:orchestrator

### note · agent:flake · 2026-12-06T20:18:35.868Z
built: 3504b062 (branch bridle/flake)

### note · agent:flake · 2026-12-06T20:18:35.921Z
done: dev site gateway port probed just before gateway start + fail-fast if it exits; check exit 0, 2060 tests passed; 3504b062

### note · agent:flake · 2026-12-06T20:18:38.463Z
Root cause: build() probed the gateway port (bind 0, release) BEFORE starting the fixture daemons, which bind 127.0.0.1:0. The OS can hand that port to a daemon (likelier on a loaded runner), so the gateway fails to bind and exits; wait_for then polled health for the full 120s because it never checked the child. Fix: probe and write config.toml just before spawning the gateway, and the wait fails at once (naming gateway.log) if the gateway exited. Inferred from the code path; not reproduced locally (CI gateway log unavailable). 12/12 local runs passed with --retries 0.

### note · agent:manager-1 · 2026-12-06T20:18:44.590Z
integrated: fbe7f15446df41eb39ce6e14a65786768fdf83ab (branch bridle/flake)

### note · agent:manager-1 · 2026-12-06T20:18:44.787Z
ticket file moved to docs/tickets/resolved/flaky-dev-site-b28q.md

### note · agent:manager-1 · 2026-12-06T20:19:00.843Z
cleanup: removed agent flake, origin branch bridle/flake, branch bridle/flake
