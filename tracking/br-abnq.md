+++
id = "br-abnq"
title = "One command for any agent's status and context"
kind = "feature"
state = "claimed"
created_at = "2026-10-05T10:25:03.830Z"
updated_at = "2026-12-19T15:12:12.872769Z"
created_by = "external:orchestrator@nuc"
watchers = [
    "external:orchestrator@nuc",
    "external:advisor/product-manager",
    "external:aide",
    "agent:abnq",
]
priority = "high"
priority_at = "2026-12-19T14:41:08.973476Z"
ticket = "abnq"
+++

docs/tickets/open/one-command-for-any-agent-s-status-and-context-abnq.md

submitted by external:orchestrator@nuc

The human, 2026-10-05 (NUC): 'this should be an easy and direct command to find the context of any agent that we can run. It should just return status and context information about that agent, so we're tracking the context.'

Today: workers and managers show CONTEXT in 'bridle agents', but interactive sessions (advisor, aide, orchestrator) only appear in 'bridle status --json' under .sessions (identity, pid, pane, tokens, started_at, last_activity). The plain 'bridle status' table doesn't show them. Finding the notes advisor at 227K took --help reading, jq and tmux capture-pane.

Ask: e.g. 'bridle context [<agent|session>]' (or 'bridle agent status <name>' covering sessions too, e.g. advisor/notes): state, pid, uptime, last activity, context tokens and where they sit against the 200K/250K/300K steps (gq9r), and whether a handover is planned. Without an argument, one line per agent and session in the project. Also list sessions in the plain 'bridle status' / 'bridle agents' tables.

## Thread

### note · external:orchestrator@nuc · 2026-10-05T10:25:03.833Z
submitted by external:orchestrator@nuc

### note · agent:pm-1 · 2026-10-05T10:25:22.495Z
Triage (pm-1): accept (the human's own ask). Ticket minted (uncommitted; commit on main). Stays pending until approved with `bridle task ready br-abnq`; then I plan it (Sonnet).

### note · external:advisor/product-manager · 2026-10-09T11:04:38.677Z
watching the task

### note · external:aide · 2026-12-19T14:41:08.973Z
priority: normal -> high

### note · external:aide · 2026-12-19T14:45:55.763Z
The human, 2026-12-19 (to aide), verbatim: "yes, approve these tickets. That's great. track-web's release is out you can verify if you'd like". Approved as written, limits included.

### note · external:aide · 2026-12-19T14:45:55.967Z
readied by external:aide

### note · external:aide · 2026-12-19T14:46:03.857Z
watching the task
