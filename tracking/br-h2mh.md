+++
id = "br-h2mh"
title = "CI watcher announces weeks-old runs as new: false 'CI failed' alerts while main is green"
kind = "bug"
state = "claimed"
created_at = "2026-12-30T15:01:53.838Z"
updated_at = "2026-12-30T15:13:53.950600Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-replay",
]
summary = "CI watcher: the first look's newest pushed_order is kept as State.floor; a later unseen commit below it is inserted as history (seen None) and announces nothing. Commits already in seen are unchanged. Test: an_older_list_never_replays_history_after_the_first_look (ci.rs). Design text updated in docs/design/agent-host/operating-model.md. Caveat: an empty first look sets no floor, so older runs seen later are still announced (the existing an_older_commit_never_replaces test depends on that)."
ticket = "h2mh"
+++

docs/tickets/open/ci-old-runs-replayed-h2mh.md

## Thread

### note · external:orchestrator · 2026-12-30T15:02:00.319Z · project=dalek-home
readied by external:orchestrator
