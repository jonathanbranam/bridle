+++
id = "br-xgrr"
title = "Watcher notices for a session in another project: reach where it listens, or say where"
kind = "fix"
state = "claimed"
created_at = "2026-12-22T22:33:23.737Z"
updated_at = "2026-12-23T06:01:58.728106Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:addr-notices",
]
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
