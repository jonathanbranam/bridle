+++
id = "br-abnq"
title = "One command for any agent's status and context"
kind = "feature"
state = "integrated"
created_at = "2026-10-05T10:25:03.830Z"
updated_at = "2026-12-19T15:42:52.428155Z"
created_by = "external:orchestrator@nuc"
watchers = [
    "external:orchestrator@nuc",
    "external:advisor/product-manager",
    "external:aide",
    "agent:abnq",
]
priority = "high"
priority_at = "2026-12-19T14:41:08.973476Z"
branch = "bridle/abnq"
commit = "bdfff5a826a6c6efc2eaa10f91db68f5b6ff1680"
summary = """
Added `bridle agent status [<name>]` (GET /v1/agent-status): a verdict (working / listening / stuck: why / not running / unknown) and the evidence, for spawned agents, aide and advisor sessions, and the orchestrator. The diagnosis is in crates/bridle-daemon/src/diagnose.rs (session_verdict, agent_verdict) for br-446k to reuse. `bridle agents` also lists sessions (JSON unchanged); `bridle status` already did. aide.md and orchestrator.md use the command instead of waiter_open. Docs: docs/design/agent-host/agents.md "Diagnosis", cli.md, api.md.

Verified by hand on Claude Code 2.1.353 in a throwaway tmux session, `~/.claude/sessions/<pid>.json`: `waiting` + waitingFor "permission prompt" (permission prompt) or "input needed" (question dialog); `shell` = turn over with a background shell; `idle`; `busy`; no file at the folder-trust dialog. So the Notification hook is not needed. The new contract test covers busy and idle only (waiting needs a terminal); only that test was run live.

Choices to revisit if wrong: a waiter stopped with --stop reads as stuck; `idle` with an open waiter, or a waiter not from this session, reads as unknown; a daemon under 1 min old with no waiter is unknown. Daemons must upgrade to answer the command. Not tried against a live registered aide/advisor on a new daemon (tests use a fake record for the orchestrator path)."""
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

### note · agent:abnq · 2026-12-19T15:42:18.397Z
built: e4534b9b (branch bridle/abnq)

### note · agent:abnq · 2026-12-19T15:42:18.463Z
done: bridle agent status [<name>] with shared diagnosis in diagnose.rs; waiting states verified on 2.1.353 (no blocker); just check exit 0, 2102 tests run, 2102 passed, 7 skipped; only the new contract test run live; e4534b9b

### note · agent:manager-6 · 2026-12-19T15:42:30.999Z
integrated: bdfff5a826a6c6efc2eaa10f91db68f5b6ff1680 (branch bridle/abnq)

### note · agent:manager-6 · 2026-12-19T15:42:31.176Z
ticket file moved to docs/tickets/resolved/one-command-for-any-agent-s-status-and-context-abnq.md

### note · agent:manager-6 · 2026-12-19T15:42:52.428Z
cleanup: removed agent abnq, origin branch bridle/abnq, branch bridle/abnq
