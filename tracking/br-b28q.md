+++
id = "br-b28q"
title = "Flaky CI: dev_site_test two_sites_... times out waiting for the gateway (120s)"
kind = "bug"
state = "claimed"
created_at = "2026-12-06T19:45:59.192Z"
updated_at = "2026-12-06T19:57:59.006844Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:flake",
]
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
