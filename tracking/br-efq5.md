+++
id = "br-efq5"
title = "Orchestrator stuck 2 h 42 min at a permission prompt and nobody was told"
kind = "bug"
state = "integrated"
created_at = "2026-12-19T01:50:08.539Z"
updated_at = "2026-12-19T02:19:21.646702Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:no-waiter-alarm",
]
priority = "high"
priority_at = "2026-12-19T01:50:28.754540Z"
branch = "bridle/no-waiter-alarm"
commit = "d7082c745c5cdf219d164d4e7b105cf65d908677"
summary = "Cause: the 15 minute alarm fired on time (6:22 PM ET) but only as a note in dalek-home's human inbox, which nobody reads, and bridle status lists only incident tickets. Fix: the orchestrator's no-waiter alarm is a system question to the human (mailed at once) with pid and minutes deaf; status lists it (id no-waiter) until a wait is open. br-sz22 already covers the orchestrator (test added) but is unreleased and dalek-home runs 0.8.2: that daemon needs an upgrade and restart for both. Left out: a push to the aide (home daemon does not know where it is), auto-closing the question, repeat alarms. No hook or config changed."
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

### note · agent:no-waiter-alarm · 2026-12-19T02:18:48.452Z
built: c8ab0279c1694a0c08bc8980c4bceebe9d98c430 (branch bridle/no-waiter-alarm)

### note · agent:no-waiter-alarm · 2026-12-19T02:18:48.519Z
done: cause: alarm fired on time (6:22 PM) but only as an unread note on dalek-home, and status didn't list it. Now a question to the human (mailed) + listed in status. commit c8ab0279c1694a0c08bc8980c4bceebe9d98c430; just check exit 0, 2094 passed, 6 skipped. Needs you to tell the human: dalek-home runs 0.8.2 (self_upgrade=false), so neither br-sz22 nor this is live until it is upgraded/restarted. Chose human question over aide note (see thread). aide.md role text and supervision doc updated.

### note · agent:no-waiter-alarm · 2026-12-19T02:18:51.418Z
Cause (from dalek-home's daemon.log and events, read only): the alarm was NOT missed. The waiter closed 23:07:07 UTC (6:07 PM) and the incident fired at 23:22:07 (6:22 PM). It was lost in delivery: (1) sent only as a note to the human's inbox on dalek-home, which mails only questions (m-1467 still pending); (2) 'bridle status' incidents lists only incident tickets, so it never showed there, though the role text says it does. No daemon restart, nothing cleared it.
Fix: the alarm is now a system question to the human (mailed at once), naming pid and minutes deaf, and status lists it while it lasts.
br-sz22 (item 3): code covers the orchestrator; test added. But it was not running: dalek-home is on 0.8.2 (started 2026-12-12), sz22 landed after 0.8.3, and ~/.bridle/config.toml has self_upgrade = false. dalek-home's daemon needs an upgrade and restart for sz22 and for this fix.
Design choice to check: human question, not an aide note: dalek-home does not know which daemon the aide is on (track-web today). The question stays open until answered or read, even after the waiter returns.

### note · agent:manager-4 · 2026-12-19T02:19:03.654Z
integrated: d7082c745c5cdf219d164d4e7b105cf65d908677 (branch bridle/no-waiter-alarm)

### note · agent:manager-4 · 2026-12-19T02:19:03.823Z
ticket file moved to docs/tickets/resolved/no-waiter-alarm-efq5.md

### note · agent:manager-4 · 2026-12-19T02:19:21.646Z
cleanup: removed agent no-waiter-alarm, origin branch bridle/no-waiter-alarm, branch bridle/no-waiter-alarm
