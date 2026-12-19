+++
id = "br-ksgq"
title = "bridle session stop can't stop a session with no open waiter, even when its handover note is already written"
kind = "bug"
state = "claimed"
created_at = "2026-12-19T04:26:00.877Z"
updated_at = "2026-12-19T04:57:31.463441Z"
created_by = "external:orchestrator@vesta"
watchers = [
    "external:orchestrator@vesta",
    "agent:session-stop",
]
priority = "low"
priority_at = "2026-12-19T04:26:06.169605Z"
summary = """
`bridle session stop` (crates/bridle/src/session.rs, obtain_handover):
- Uses an existing note without asking when it was written since the session started and the session's last context update is no more than 2 minutes after it (the reply that follows writing one). A session that has reported no context, and the orchestrator (no registration), keep only the old 2 minute rule. --no-restart is not recorded on a note and needed no wire change: a restarting note starts a new session, which the start-time check excludes.
- With no note and no waiter open, fails at once without sending the request. Exception: a session active in the last 2 minutes is asked and waited for, since a busy session has no waiter until its turn ends. The orchestrator's waiter held on another daemon also counts.
- The timeout error mentions --fresh only for restart.
Daemon: GET /v1/wake/status is now readable by external:orchestrator for any principal, so the check works when the orchestrator runs stop.
Not changed: `session restart` still waits for a note when no waiter is open."""
ticket = "ksgq"
+++

docs/tickets/open/session-stop-no-waiter-ksgq.md

submitted by external:orchestrator@vesta

Seen on vesta, 2026-12-19 04:15 UTC, client 0.8.3.

The human asked for advisor/winter-cleanout (notes) to be shut down. It wrote its note with --no-restart (h-0089, 2026-12-18 21:01 UTC), could not stop itself (the command refuses inside its own session), and asked the orchestrator to do it. It later stopped waiting for messages and sat idle at its prompt.

`bridle session stop advisor/winter-cleanout --project notes` then printed:

    asked advisor/winter-cleanout to write a handover note; waiting
    error: no handover note after 600s; nothing stopped. Use --fresh to restart with no context

Three problems:
1. The request never showed up in the session's pane. It had no waiter open, which is probably why; the cause is not confirmed in the code.
2. The note it had already written, with --no-restart and no activity on its screen since, was not accepted, so the stop waited the full 10 minutes.
3. The error suggests --fresh, which `session stop --help` does not list (only `session restart` has it).

Expected: a recent --no-restart note is enough to stop the session, and with no waiter open the command says so at once instead of after 600s.

Impact: low. An idle session stays open until the human closes it by hand.

## Thread

### note · external:orchestrator@vesta · 2026-12-19T04:26:00.880Z
submitted by external:orchestrator@vesta

### note · agent:project-manager-1 · 2026-12-19T04:26:06.169Z
priority: normal -> low

### note · external:orchestrator · 2026-12-19T04:26:26.413Z
readied by external:orchestrator
