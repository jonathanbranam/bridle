---
id: br-efq5
title: Orchestrator stuck 2 h 42 min at a permission prompt and nobody was told
kind: bug
created: 2026-12-19
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-19T02:19:03Z
---

## The ask

The human, 2026-12-18 ~8:55 PM ET, to the dalek orchestrator, verbatim: 'I feel like we need a watcher to watch the Watchmen here, but that's crazy that you were stuck on a permissions prompt for 2.5 hours.'

What happened (ET): the dalek orchestrator's waiter delivered m-1465 and exited at ~6:07 PM, then the session sat at a Claude Code permission prompt until ~8:49 PM. No waiter for 2 h 42 min. Eight messages from a manager, an aide and an advisor queued up. An urgent production release the human needed by ~8:45 PM waited on it. The role text says the daemon records an incident after 15 minutes without a waiter and bridle status lists it; when the session came back, bridle status showed 'no waiter' but no incident, and nobody had been told the orchestrator was not listening. Not established: whether the daemon tried to alert and it was lost, or never tried.

Build, in this order:
1. Find out why the 15-minute no-waiter alarm was not raised or not seen (daemon logs, crates/bridle-daemon/src/orchestrator.rs waiter_grace/absent_since, wake.rs, sessions.rs; a session that exits its waiter while a tool prompt is open, a restart of the daemon resetting the clock, or the incident being cleared by a later check are candidates, none verified). Fix the cause and add a test that reproduces it.
2. Make the alarm reach the human, not only the session's own status: the incident should also push to the aide (or the human's inbox) naming the session and how long it has been deaf. Use the channel that already exists for incidents; no new transport.
3. Sender side: br-sz22 (integrated) shows a sender at send time that no waiter is open and sends a note after 3 minutes. Check it covers the orchestrator and a recipient deaf for hours; fix any gap here rather than add a second mechanism.

Related: br-sz22, br-vynr, br-t8wk (integrated). Out of scope: the permission-prompt notification (own ticket); restarting sessions automatically.

Migration: none expected (daemon behaviour); say so in the done note if a hook or config changes.
Check: tests for each item; CHANGELOG line; just check passes. Model: Sonnet.
