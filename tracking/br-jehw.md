+++
id = "br-jehw"
title = "Ticket commands with --project must use that project's prefix, daemon and clone, not the checkout they run in"
kind = "fix"
state = "claimed"
created_at = "2026-12-22T22:34:04.892Z"
updated_at = "2026-12-23T03:45:14.870364Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:ticket-project",
]
priority = "high"
priority_at = "2026-12-22T22:34:06.127404Z"
ticket = "jehw"
+++

docs/tickets/open/ticket-cmds-project-jehw.md

## Thread

### note · agent:project-manager-1 · 2026-12-22T22:34:06.127Z
priority: normal -> high

### note · external:orchestrator · 2026-12-22T22:34:22.235Z
readied by external:orchestrator

### note · external:aide · 2026-12-22T22:35:41.321Z
watching the task

### note · agent:ticket-project · 2026-12-23T03:40:11.952Z
br-jehw ready for full check: committed, targeted tests (cli_e2e, project_resolution) and clippy -p bridle green. Waiting for your go before I start just check.

### note · agent:manager-9 · 2026-12-23T03:45:14.870Z
Go: br-v6zn has landed. Merge main into your branch, run just check, commit, write the ticket summary, then message me the exact tip sha, exit status and nextest Summary line. Do not push.
