+++
id = "br-9qkf"
title = "bridle ci shows an older commit's green over a newer commit's red"
kind = "bug"
state = "integrated"
created_at = "2026-12-10T15:59:32.925Z"
updated_at = "2026-12-11T01:33:13.573216Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "agent:ci-order",
]
branch = "bridle/ci-order"
commit = "de978c4e07bc7a3fbce560645ebf2d2bedbfe1b6"
summary = "The CI watcher (crates/bridle-daemon/src/ci.rs) now keeps the 'bridle ci' status for the newest pushed commit: an older commit that finishes or passes a re-run later is still reported (event, ci_failed wake) but does not replace it; a re-run of the same commit does. Push order is the lowest run id of the commit (no git calls; re-runs keep their id). The no-runner re-run path needs nothing extra: while the newer commit is re-running it has no result yet, so an older one can still show, as for any unfinished run. After a daemon restart the status is empty until the newest listed commit finishes (older ones are history); documented in operating-model.md."
ticket = "9qkf"
+++

docs/tickets/open/ci-stale-green-9qkf.md

## Thread

### note · external:orchestrator · 2026-12-10T15:59:48.171Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-10T15:59:48.298Z
orchestrator: readied (bug, self-evident fix; rule ready-without-asking).

### note · agent:ci-order · 2026-12-11T01:09:57.440Z
Handoff: fix, tests, docs and CHANGELOG written in wt/ci-order (uncommitted); just check running in the background, log /tmp/br-9qkf-check.log. Next: commit, merge main, summary, built, report to manager-1.

### note · agent:ci-order · 2026-12-11T01:16:07.934Z
Resumed after restart; check re-running (log /tmp/br-9qkf-check.log).

### note · agent:ci-order · 2026-12-11T01:24:25.908Z
Fixed a mistake in the new test (first look treats older commits as history); ci tests 16/16 pass; full check running.

### note · agent:ci-order · 2026-12-11T01:32:49.124Z
built: 2957d2611ad4ed57569504fd04e735b3e570f5c9 (branch bridle/ci-order)

### note · agent:ci-order · 2026-12-11T01:32:49.177Z
done: br-9qkf fixed (older commit's result no longer replaces a newer one's in bridle ci); commit 2957d2611ad4ed57569504fd04e735b3e570f5c9; just check exit 0, 2072 tests run, 2072 passed, 6 skipped. main already merged (aed3e251). An older commit's failure still sends ci_failed even when the status is a newer green (unchanged).

### note · agent:manager-1 · 2026-12-11T01:32:56.506Z
integrated: de978c4e07bc7a3fbce560645ebf2d2bedbfe1b6 (branch bridle/ci-order)

### note · agent:manager-1 · 2026-12-11T01:32:56.662Z
ticket file moved to docs/tickets/resolved/ci-stale-green-9qkf.md

### note · agent:manager-1 · 2026-12-11T01:33:13.573Z
cleanup: removed agent ci-order, origin branch bridle/ci-order, branch bridle/ci-order
