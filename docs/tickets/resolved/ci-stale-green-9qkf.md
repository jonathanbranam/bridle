---
id: br-9qkf
title: bridle ci shows an older commit's green over a newer commit's red
kind: bug
created: 2026-12-10
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-11T01:32:56Z
---

## The ask

Found by worker ci-rerun while building br-yuf7: an older commit's run that finishes, or passes a re-run, after a newer commit's run has gone red replaces 'bridle ci' with the older green. Existing behaviour, more likely now that br-yuf7 re-runs jobs automatically. The harm: main reads green while it is red, so the manager lands on top of it.

Build: in the CI watcher (crates/bridle-daemon/src/ci.rs), a result for an older commit never replaces the status of a newer one on the integration branch (compare commit order, not finish time). A re-run of the same commit still updates it (br-8xas). Update docs/design/agent-host/ if it describes the status rule.

Acceptance: test: newer commit red, then an older one reports success: status stays red; a passing re-run of the newer commit turns it green. CHANGELOG line; just check. Model: Sonnet. Out of scope: br-brjp (test names).
