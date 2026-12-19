+++
id = "br-efq5"
title = "Orchestrator stuck 2 h 42 min at a permission prompt and nobody was told"
kind = "bug"
state = "claimed"
created_at = "2026-12-19T01:50:08.539Z"
updated_at = "2026-12-19T02:03:17.537061Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:no-waiter-alarm",
]
priority = "high"
priority_at = "2026-12-19T01:50:28.754540Z"
ticket = "efq5"
+++

docs/tickets/open/no-waiter-alarm-efq5.md

submitted by external:orchestrator

Asked for by the human, 2026-12-18 about 8:55 PM ET, talking to the dalek orchestrator (verbatim): "I feel like we need a watcher to watch the Watchmen here, but that's crazy that you were stuck on a permissions prompt for 2.5 hours."

What happened (times ET): the dalek orchestrator's session waited on a Claude Code permission prompt from about 6:07 PM to 8:49 PM. Its waiter had delivered m-1465 and exited at about 6:07 PM, so no waiter was open for 2 h 42 min. Eight messages from a manager, an aide and an advisor queued up, the last one saying so in words ("You have 8 unread messages since 6:18 PM ET"). An urgent production release the human needed by about 8:45 PM waited on this session the whole time.

The gap: the role text says the daemon records an incident after 15 minutes without a waiter, and that bridle status lists it. When the session came back, bridle status showed "no waiter" but no incident, and neither the aide nor the advisor had been told the orchestrator was not listening. Not established: whether the daemon tried to alert and it got lost, or never tried.

Wanted:
1. Find out why the 15-minute no-waiter alarm was not seen, and make it reach the human (push or the aide), not only this session's own status.
2. When a session is stopped at a permission prompt, tell the human quickly (a few minutes), naming the session and the command waiting. Claude Code's Notification hook may be enough for this; not checked.
3. Tell a sender when the recipient has not been listening for some time, so the aide learns it at the first message and not two hours later.
Same need for aides, advisors and managers, if it comes for free. br-sz22 (aide without a waiter goes unnoticed) and br-vynr are related and integrated.

## Thread

### note · external:orchestrator · 2026-12-19T01:50:08.542Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-19T01:50:28.754Z
priority: normal -> high

### note · external:orchestrator · 2026-12-19T01:52:21.446Z
readied by external:orchestrator
