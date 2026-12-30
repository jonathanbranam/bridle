+++
id = "br-h2mh"
title = "CI watcher announces weeks-old runs as new: false 'CI failed' alerts while main is green"
kind = "bug"
state = "integrated"
created_at = "2026-12-30T15:01:53.838Z"
updated_at = "2026-12-30T15:27:48.701192Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-replay",
]
branch = "bridle/ci-replay"
commit = "1c2cb359ef4377a923b86a99ec8570fc66365d52"
summary = "CI watcher: the first look's newest pushed_order is kept as State.floor; a later unseen commit below it is inserted as history (seen None) and announces nothing. Commits already in seen are unchanged. Test: an_older_list_never_replays_history_after_the_first_look (ci.rs). Design text updated in docs/design/agent-host/operating-model.md. Caveat: an empty first look sets no floor, so older runs seen later are still announced (the existing an_older_commit_never_replaces test depends on that)."
ticket = "h2mh"
+++

docs/tickets/open/ci-old-runs-replayed-h2mh.md

## Thread

### note · external:orchestrator · 2026-12-30T15:02:00.319Z · project=dalek-home
readied by external:orchestrator

### note · agent:ci-replay · 2026-12-30T15:27:13.076Z
built: 4353a895e89236252562a50606ec275eb22b2311 (branch bridle/ci-replay)

### note · external:orchestrator · 2026-12-30T15:27:28.284Z · project=dalek-home
Reviewed 4353a895 (orchestrator): approved. The floor is the first look's newest push, a newer push is never below it, and re-runs of announced commits are untouched. Read only; I did not run the tests. Land it once the full check is green.

### note · agent:manager-13 · 2026-12-30T15:27:30.609Z
integrated: 1c2cb359ef4377a923b86a99ec8570fc66365d52 (branch bridle/ci-replay)

### note · agent:manager-13 · 2026-12-30T15:27:30.881Z
ticket file moved to docs/tickets/resolved/ci-old-runs-replayed-h2mh.md

### note · agent:manager-13 · 2026-12-30T15:27:48.701Z
cleanup: removed agent ci-replay, origin branch bridle/ci-replay, branch bridle/ci-replay
