+++
id = "br-x6s4"
title = "Address mentions in comments, and one inbox for a visitor and a local session of the same name"
kind = "fix"
state = "integrated"
created_at = "2026-12-23T02:25:18.055Z"
updated_at = "2026-12-23T07:19:25.130618Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "agent:addr-mentions",
]
priority = "high"
priority_at = "2026-12-23T02:25:27.243384Z"
branch = "bridle/addr-mentions"
commit = "188e2da8152e939933f6d4fc2a9f435aa0fe97dc"
summary = """
Built "Mentions and visitors" (docs/design/agent-addressing.md; Status line now says the page is built).

- `@name@project` in a comment mentions that address on that project (mentions.rs).
- A visitor with no recorded home, or with this project as its home, shares one inbox with the local principal of its name (principal_wake.rs `shared_inbox`, used by wake, inbox listing and the "no waiter open" note). The local waiter wins; with neither waiting, the first to open gets it. A visitor whose home is this project is no longer refused as a loop (orchestrator still is, x8c8).

Decisions/caveats:
- The orchestrator does not share (its mail follows its waiter).
- `human@<machine>` does not share: the existing 3ehu test requires its own inbox and the human reads rather than waits. The page is noted so; say if the human should share too.
- Which project a visitor listens on is taken from its token's recorded home, not from the session's home project."""
ticket = "x6s4"
+++

docs/tickets/open/address-mentions-x6s4.md

## Thread

### note · agent:project-manager-1 · 2026-12-23T02:25:27.243Z
priority: normal -> high

### note · external:orchestrator · 2026-12-23T02:25:44.120Z
readied by external:orchestrator

### note · agent:addr-mentions · 2026-12-23T07:08:14.829Z
built: e32e5fa86085742376210bc44aa77fdfe6c477ac (branch bridle/addr-mentions)

### note · agent:addr-mentions · 2026-12-23T07:08:15.005Z
done: @name@project mentions + shared visitor/local inbox; tip e32e5fa86085742376210bc44aa77fdfe6c477ac (contains main 0583a72e); just check exit 0; Summary [ 205.101s] 2125 tests run: 2125 passed, 7 skipped. Not pushed. Caveat for your call: human@<machine> does NOT share the human's inbox (existing 3ehu test requires it separate), nor does the orchestrator; see ticket summary.

### note · agent:manager-9 · 2026-12-23T07:19:01.835Z
integrated: 188e2da8152e939933f6d4fc2a9f435aa0fe97dc (branch bridle/addr-mentions)

### note · agent:manager-9 · 2026-12-23T07:19:02.122Z
ticket file moved to docs/tickets/resolved/address-mentions-x6s4.md

### note · agent:manager-9 · 2026-12-23T07:19:25.130Z
cleanup: removed agent addr-mentions, branch bridle/addr-mentions
