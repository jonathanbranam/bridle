---
id: br-446k
title: Detect stuck agents and unread messages, say why, and tell the sender and the human once
kind: feature
created: 2026-12-19
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: [br-abnq]
related: [br-jgvm, br-efq5, br-sz22, br-t8wk]
resolved: 2026-12-19T16:14:22Z
---

## The ask

The human, 2026-12-19 ~9:40 AM ET (to aide), verbatim:

> We need a solution, ideally it discovers various types of stalls. We can combine these or implement them separately as you think:
>
> 1. "stuck agents" - unread messages - this is a big one that would detect multiple kinds of failures. It means that the system detects various kinds of problems; also important is when one agent has messaged another, they should have a carefully tuned (not spammy) way of being told "the agent you messaged did not receive it";
> 2. why are they unread - this would be a second capability that could be triggered in various situations - use available tools and research to identify why an agent is "stuck" for various reasons.
> 3. "stuck agent" - detect a stuck agent separately from having unread messages; if possible, we detect agents that are stuck regardless of whether they have pending messages. Does not need to be aggressive; finding them within 5-15min is OK

(Item 4, the status command, is br-abnq. This ticket uses its diagnosis and does not write a second one.)

## Build

The daemon checks, about once a minute, every live interactive session (orchestrator, aide, advisors) and every spawned agent with the br-abnq diagnosis.

1. **Stuck agent**, with or without mail. Proposed limits, to tune:
   - at a permission prompt or a question dialog: 3 min
   - turn over and no waiter open: 5 min (today's alarm: 15 min)
   - in a turn with no sign of activity: 15 min (spawned agents already have `stall_after`, 10 min; keep it)
2. **Unread mail**: a message unread for 5 min triggers the diagnosis, also when a waiter was open at send time.
3. **The sender gets at most one note per stall**, however many messages they sent, with the reason and what is already being done, e.g. "orch-dalek-home has not read m-1465 (12 min): stuck at a permission prompt; the human was told at 6:10 PM. No need to resend." A recipient that is working normally is not stuck: no note until 15 min unread, then one saying it is mid-turn.
4. **The human gets one alert per stall**, through br-efq5's channel (a system question, mailed), naming session, reason and duration. Listed in `bridle status` until it clears. Not sent via the aide, which may be the stuck one.

One stall is one alert: this replaces the separate 15 min no-waiter alarms (br-efq5, br-t8wk) and the fixed 3 min unread note (br-sz22), rather than adding to them.

## What exists (read in the code, 2026-12-19)

- `watch_unwaited` (bridle-daemon/src/server.rs) tracks a message only if no waiter is open at send time, so mail to a lost or wedged waiter is never noticed.
- `note_one_unread` sends one note per message, gives no reason, and tells the sender to "send it again or escalate".
- `Orchestrator::check_waiter` (orchestrator.rs) alerts on a missing waiter only, after `waiter_grace`, and cannot say why.

## Check

Tests with a fake clock for each limit; one alert and one note per sender for a stall with many messages; nothing for a session stopped on purpose or a normal long turn; the alert clears on recovery. `just check`; CHANGELOG; docs/design/agent-host/ (messages.md, orchestrator-supervision.md). Say in the done note how it reaches daemons with self_upgrade off.

Out of scope: restarting or typing into a stuck session; answering prompts. Supersedes br-jgvm.
