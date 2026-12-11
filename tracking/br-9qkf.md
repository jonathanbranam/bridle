+++
id = "br-9qkf"
title = "bridle ci shows an older commit's green over a newer commit's red"
kind = "bug"
state = "claimed"
created_at = "2026-12-10T15:59:32.925Z"
updated_at = "2026-12-11T01:24:25.908902Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "agent:ci-order",
]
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
