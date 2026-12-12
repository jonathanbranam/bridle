---
id: br-tksz
title: bridle ci shows no result after a daemon restart until the next CI run
kind: bug
created: 2026-12-12
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-12T17:06:53Z
---

## The ask

Fix: after a daemon restart, 'bridle ci' must report the newest finished CI run on the integration branch without waiting for a new push. Today it answers 'no CI result yet (is [ci] github on?)' after every upgrade restart, although origin/main has a finished run (seen 2026-12-12, head 3120deeb, success), so the manager holds landings and asks the orchestrator to run gh. Look at CiWatcher in crates/bridle-daemon/src/ci.rs (tick: the first look reports only the newest commit and marks older ones as history; 'last' is in memory) and crates/bridle/src/commands/misc.rs (the error text). Find the real cause first; candidates, not verified: the newest commit's runs are still in progress on the first look so the older finished one is marked history and never fills 'last'; or no tick has run yet. Filling 'last' from history must not re-announce it or re-wake the manager. The error text must not suggest [ci] github is off when it is on. Check: a test that a daemon started with a finished run already on GitHub reports that run, including when a newer run is still in progress; just check passes; CHANGELOG line. Model: Sonnet. Out of scope: persisting CI status in the database unless the cause needs it; naming failed tests (br-brjp). Related: br-9qkf.
