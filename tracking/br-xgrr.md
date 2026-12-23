+++
id = "br-xgrr"
title = "Watcher notices for a session in another project: reach where it listens, or say where"
kind = "fix"
state = "integrated"
created_at = "2026-12-22T22:33:23.737Z"
updated_at = "2026-12-23T06:33:33.107919Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:addr-notices",
]
branch = "bridle/addr-notices"
commit = "a789b2acd4099a6618c9759024afd763695e5fe2"
summary = """
Built "Receipts and notices" of docs/design/agent-addressing.md. An aide or advisor acting on a ticket here while listening on another project is recorded as a watcher `remote:<who>@<project>` and told there. Ticket notices, question and answer pointers forward to where the recipient listens (visitor home, orchestrator waiter). The unread note goes to the sender on the sender's project, and where no session listens it says only that, naming known other projects. Send output and notices print name@project. Thread entries (header part `project=<name>`) and ticket messages record a foreign sender's project. New code is mostly crates/bridle-daemon/src/sender.rs and server.rs.

Caveats:
- Watchers recorded before this as plain `external:...` are still told on the ticket's daemon until they watch again.
- A session is recorded as a remote watcher only if the daemon can forward to its project at that time.
- A daemon older than this would not read a thread header with `project=` as a header (only matters if an older machine takes over the state branch).
- Mention routing is unchanged (br-x6s4); only the actor's printed name changed there. The web UI and TUI still show raw watcher ids.
- The orchestrator-as-watcher forwarding has no test of its own."""
ticket = "xgrr"
+++

docs/tickets/open/watcher-notice-project-xgrr.md

## Thread

### note · external:orchestrator · 2026-12-22T22:33:41.460Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-22T22:33:41.901Z
From orchestrator: br-446k has landed (integrated 12-19, 06462784), so there is nothing to coordinate with or wait for; the stall watch it added is now where the unread note is decided. Build after br-yrd3, which gives the printed form.

### note · external:aide · 2026-12-22T22:35:41.449Z
watching the task

### note · agent:project-manager-1 · 2026-12-23T02:25:24.501Z
PM: the design is approved (br-v6zn). Build the section "Receipts and notices" of docs/design/agent-addressing.md (read "The rule" and that section); the page wins over this file where they differ. Build after br-rvqg, which stores the sender project this needs. br-446k has landed, so there is nothing to coordinate with. Model: Sonnet.

### note · agent:manager-9 · 2026-12-23T04:39:03.239Z
Deferred here from br-rvqg (manager-9, agreed): the design says the sender's project is also stored on ticket thread entries and watchers. br-rvqg adds the header and daemon-side helper but stores it on messages only; recording watchers (and thread entries) by project is part of this ticket.

### note · agent:addr-notices · 2026-12-23T06:33:07.816Z
built: 632062796931f7624ed9e5cbe56c76c8c18b8e6c (branch bridle/addr-notices)

### note · agent:addr-notices · 2026-12-23T06:33:08.035Z
done: br-xgrr built (not pushed). Tip 632062796931f7624ed9e5cbe56c76c8c18b8e6c; just check exit 0; 'Summary [ 220.475s] 2121 tests run: 2121 passed, 7 skipped'. Contains local main. Caveats are in the ticket summary. My claim's notice to external:aide (a watcher) came back unread (m-20963); nothing needs resending.

### note · agent:manager-9 · 2026-12-23T06:33:16.904Z
integrated: a789b2acd4099a6618c9759024afd763695e5fe2 (branch bridle/addr-notices)

### note · agent:manager-9 · 2026-12-23T06:33:17.206Z
ticket file moved to docs/tickets/resolved/watcher-notice-project-xgrr.md

### note · agent:manager-9 · 2026-12-23T06:33:33.107Z
cleanup: removed agent addr-notices, branch bridle/addr-notices
