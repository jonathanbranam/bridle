---
id: br-ksgq
title: bridle session stop can't stop a session with no open waiter, even when its handover note is already written
kind: bug
created: 2026-12-19
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-19T05:07:44Z
---

## The ask

Seen on vesta 2026-12-19 04:15 UTC, client 0.8.3 (reported by external:orchestrator@vesta). advisor/winter-cleanout (project notes) wrote its handover note with --no-restart (h-0089), could not stop itself, stopped waiting and sat idle. 'bridle session stop advisor/winter-cleanout --project notes' asked it to write a note, waited 600s and failed: 'no handover note after 600s; nothing stopped. Use --fresh to restart with no context'.

Expected: (1) a recent --no-restart note with no activity since is enough to stop the session, without asking again; (2) with no waiter open the command says so at once instead of waiting 600s (the request likely never reached the pane; cause not confirmed in the code); (3) the error does not suggest --fresh, which 'session stop --help' does not list (only restart has it).

Likely files: the session stop/restart code in crates/bridle/src (session.rs and commands) and the daemon's handover handling; docs/design/cli.md.

Check: a test for each of the three; CHANGELOG line; just check passes. Model: Sonnet. Out of scope: typing into tmux panes; letting a session stop itself.
