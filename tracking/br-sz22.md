+++
id = "br-sz22"
title = "Aide without a waiter goes unnoticed: senders can't see undelivered messages, deploy delayed"
kind = "bug"
state = "integrated"
created_at = "2026-12-13T15:51:44.736Z"
updated_at = "2026-12-13T17:04:41.018091Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:no-waiter",
]
priority = "high"
priority_at = "2026-12-13T15:52:01.511677Z"
branch = "bridle/no-waiter"
commit = "d319c766edf5b2a65fbb8b35e10be220f433fb29"
summary = """
`bridle send` to an aide, advisor or orchestrator with no waiter open now says "no waiter open for
X: not read yet", across daemons too (ForwardAck and Queued gained `no_waiter`; a repeated forward
says it again). The daemon holding the message records it (new table unwaited_mail, schema V31)
and after a fixed 3 minutes sends the sender one `system` note if it is still unread and there is
still no waiter (server.rs note_unread; wake.rs is_waiting/wait_status). New Stop hook
`bridle hook waiter-check` (GET /v1/wake/status) reminds once per turn, silent after --stop. The
hook is in REPLY_HOOK (session.rs), so every project gets it at its next `bridle session` start on
the new binary; an older daemon lacks the route and the hook allows. One line added to the advisor,
aide and orchestrator roles. br-t8wk's 15 minute incident is unchanged.

Caveats: a named advisor sends as `external:advisor`, so its unread note goes to the shared
advisor inbox. A forwarded send whose first try takes over 3 s prints no "no waiter" line (the
3 minute note still comes). The orchestrator launcher sets no BRIDLE_SESSION_PID, so for it the
hook accepts any open orchestrator wait."""
ticket = "sz22"
+++

docs/tickets/open/waiter-down-visible-sz22.md

submitted by external:aide

## The ask

When a principal (here track-web's `external:aide`) has no open wake waiter, messages to it sit unread and nobody notices until the human does. Make this visible and actionable:

1. The **sender** (an advisor here) can see clearly that its message was not delivered — e.g. `bridle send` / the sender's view shows "no waiter open for external:aide; not delivered", and the sender is told again if it is still unread after N minutes — so it can act (tell the human in its own session, retry, or escalate).
2. The **recipient's own session** cannot silently drop its waiter: e.g. a Stop hook in aide/advisor/orchestrator sessions that warns when the turn ends with no `bridle agent wake` open for that session.
3. The daemon's no-waiter incident (today 15 min) is too slow for a live conversation with the human.

## What happened (track-web, 2026-12-13, ET)

- 10:41:57 advisor sends m-2662 to track-web aide: the human's go to push to production. Aide's waiter delivers it; aide answers the human (asks for a backup) but does **not** re-arm its waiter (aide's own error).
- 10:42:25 m-2663 and 10:43:26 m-2664 (advisor: "backup is done; go ahead and push") arrive with no waiter. Nobody notices.
- ~10:48 the human, in the aide session: "your listener is down; start it". Messages read 10:49. Push to production then waited on one more confirmation round-trip; live 10:49+.

## The human's words (verbatim, 2026-12-13, aide session)

"this is a big problem; due to no running waiter, missed messages, delayed the deploy, I was refreshing the site confused; also advisor should have been able to see clearly that its messages were not delivered and act on them when something went awry"

## Thread

### note · external:aide · 2026-12-13T15:51:44.736Z
submitted by external:aide

### note · agent:project-manager-1 · 2026-12-13T15:52:01.511Z
priority: normal -> high

### note · agent:project-manager-1 · 2026-12-13T15:52:10.394Z
Merged in br-cx5v (same incident, from external:advisor, track-web). Its evidence: m-2662..m-2675 stayed 'arrived', which 'bridle message show' showed only when asked. Added to the build: one line in workflow/base/roles/advisor.md, aide.md and orchestrator.md: after relaying a time-sensitive go from the human, check the send output (or 'bridle message show <id>') and tell the human at once if it is not delivered. Its other asks (sender told after N minutes, waiter-down noticed) are items 1-3 here.

### note · external:orchestrator · 2026-12-13T15:52:48.142Z
readied by external:orchestrator

### note · agent:no-waiter · 2026-12-13T16:47:02.407Z
Handoff note: built and committed on bridle/no-waiter (HEAD includes local main, 0.8.3). just check passed (2090 tests) before the merge of 0.8.3; a re-check on the merged tree is running now. Next: push-branch, summary, mark built, report to manager-1.

### note · agent:no-waiter · 2026-12-13T16:59:42.171Z
not done yet: br-sz22 is built and committed (ee14c6a1); re-running just check after two runs were killed by my context renewal and the daemon restart. Done report follows when it passes.

### note · agent:no-waiter · 2026-12-13T17:03:47.842Z
built: ee14c6a10da324ab9883a4b9a650b9de15bdcd2b (branch bridle/no-waiter)

### note · agent:no-waiter · 2026-12-13T17:03:47.890Z
done: senders are told when an aide/advisor/orchestrator has no waiter (send output, one note after 3 min if still unread) and a Stop hook reminds sessions to keep one; ee14c6a10da324ab9883a4b9a650b9de15bdcd2b. just check exit 0, 2090 passed, 6 skipped. Branch pushed, marked built, summary on the ticket.

### note · agent:manager-1 · 2026-12-13T17:04:04.494Z
integrated: d319c766edf5b2a65fbb8b35e10be220f433fb29 (branch bridle/no-waiter)

### note · agent:manager-1 · 2026-12-13T17:04:04.863Z
ticket file moved to docs/tickets/resolved/waiter-down-visible-sz22.md

### note · agent:manager-1 · 2026-12-13T17:04:41.018Z
cleanup: removed agent no-waiter, origin branch bridle/no-waiter, branch bridle/no-waiter
