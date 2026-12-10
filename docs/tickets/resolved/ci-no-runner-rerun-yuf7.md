---
id: br-yuf7
title: "CI watcher treats a macOS 'not acquired by Runner' cancel as a failed run: holds landings until someone re-runs by hand"
kind: bug
created: 2026-12-10
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-10T16:23:41Z
---

## The ask

Seen three times on 2026-12-10 (runs 48567888024, 48567916951, 48578337547) and once on 12-09 (a055e225): check (macos-latest) is cancelled with no steps run, annotation 'The job was not acquired by Runner of type hosted even after multiple attempts' (GitHub macOS arm64 capacity); ubuntu passes. The daemon sends ci_failed, the manager (no gh) holds landings and asks the orchestrator, who re-runs with gh run rerun --failed. Each round costs 15-30 min of held landings and two agents' turns.

Build: when the daemon's CI watcher (crates/bridle-daemon/src/ci.rs) sees a failed run where every non-success job is cancelled with zero steps run and a 'not acquired by Runner' annotation, re-run the failed jobs itself (at most twice per run) instead of reporting ci_failed. Report ci_failed only if the re-runs also fail, or for any real failure, naming the job, step and annotation in the wake text so the manager does not need gh. A passing re-run turns bridle ci green (br-8xas). Update docs/design/agent-host/. Managers get no gh.

Acceptance: tests with a fake gh/API response: a no-runner cancel triggers a re-run and no ci_failed wake; the re-run limit holds; a real step failure still wakes with job and step named. CHANGELOG line; just check. Model: Sonnet. Out of scope: failing test names and panic lines (br-brjp).
