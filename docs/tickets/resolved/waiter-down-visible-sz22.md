---
id: br-sz22
title: "Aide without a waiter goes unnoticed: senders can't see undelivered messages, deploy delayed"
kind: bug
created: 2026-12-13
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-13T17:04:04Z
---

## The ask

The human, 2026-12-13, verbatim: 'this is a big problem; due to no running waiter, missed messages, delayed the deploy, I was refreshing the site confused; also advisor should have been able to see clearly that its messages were not delivered and act on them when something went awry'

What happened (track-web, 2026-12-13): the aide answered a wake and ended its turn without re-arming 'bridle agent wake'; the advisor's two follow-ups sat unread about 6 minutes until the human noticed.

Build:
1. Sender sees it: when 'bridle send' goes to an external principal (aide, advisor, orchestrator) with no open waiter, the output says so plainly (no waiter open for X, not read yet) instead of only 'delivered'/'sent'. Works for sends forwarded to another project's daemon too.
2. Sender is told again: if such a message is still unread 3 minutes after sending and the recipient has no waiter, the daemon sends the sender one note naming the message, so it can tell the human, retry or escalate. Once per message. Fixed 3 minutes, no config.
3. Recipient cannot drop it silently: a Stop hook for aide, advisor and orchestrator sessions that reminds the session, at most once per turn and never blocking twice (like bridle hook link-check), when the turn ends with no wait open for that session. Silent after 'bridle agent wake --stop'.

Related: br-t8wk built the 15 minute no-waiter incident for aide and advisor sessions (crates/bridle-daemon/src/sessions.rs, orchestrator.rs); leave its timing as it is. Likely files: crates/bridle-daemon/src/wake.rs and server.rs (send and forwarding), crates/bridle-api/src/types.rs, crates/bridle/src/link_check.rs and session.rs (hook install), docs/design/agent-host/. Check how advisor sessions use waiters before adding the hook for them.

Migration: the hook must reach existing projects automatically, the same way link-check is installed; say how in the done note.

Check: tests for the send output with and without a waiter, the single unread note (none when read or a waiter is open), and the hook (no wait, wait open, after --stop); CHANGELOG line; just check passes. Model: Sonnet. Out of scope: typing into tmux panes; restarting waiters for the session.
