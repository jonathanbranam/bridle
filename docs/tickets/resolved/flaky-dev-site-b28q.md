---
id: br-b28q
title: "Flaky CI: dev_site_test two_sites_... times out waiting for the gateway (120s)"
kind: bug
created: 2026-12-06
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-06T20:18:44Z
---

## The ask

CI on main failed on 3f9f02f3 (a ticket-only commit; parent 6463305f was green), run https://github.com/jonathanbranam/bridle/actions/runs/47691589306 . 2058/2059 passed; crates/bridle/tests/dev_site_test.rs two_sites_log_in_serve_the_fixtures_and_go_down_one_at_a_time panicked at line 27: 'bridle dev site up failed; stopped what it had started: the gateway did not come up within 120s'.

Build: find why the gateway start is slow or stuck on the ubuntu runner under load (two sites started back to back; check the gateway readiness wait in the dev site code and what the site's gateway log says) and make the test reliable. Do not just raise the timeout without a reason. If it recurs before a fix, mark it #[ignore] naming this ticket (rule: flaky tests don't block main).

Acceptance: root cause stated on the thread; test passes repeatedly (run it 10+ times locally, e.g. nextest --retries 0 loop); CHANGELOG line if behaviour changed; just check. Model: Sonnet. Priority: normal, after features (the human, 2026-10-11). Out of scope: other dev_site tests, CI runner changes.
