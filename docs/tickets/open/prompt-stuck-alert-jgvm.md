---
id: br-jgvm
title: Tell the human within minutes when an agent session waits on a permission prompt
kind: feature
created: 2026-12-19
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-efq5]
---

## The ask

The human, 2026-12-18 ~8:55 PM ET, verbatim: 'I feel like we need a watcher to watch the Watchmen here, but that's crazy that you were stuck on a permissions prompt for 2.5 hours.' The dalek orchestrator sat at a Claude Code permission prompt from ~6:07 PM to ~8:49 PM and nobody was told; an urgent release waited. Split from br-efq5 (the no-waiter alarm is br-efq5's own ticket).

Build: when a bridle-run interactive session (orchestrator, aide, advisor; managers and workers if it comes free) stops at a permission prompt, tell the human within a few minutes, naming the session and the command waiting, through the channel the human already reads (the aide or the human's inbox, as incidents do). Claude Code's Notification hook (permission_prompt) may be enough; not checked, read docs/spikes/ and the Claude Code hooks docs first. Install it the way bridle installs its other hooks (bridle hook link-check, crates/bridle/src/link_check.rs and session.rs) so existing projects get it automatically; say how in the done note. A hook that fails or finds no daemon must not block the session.

Check: a test that the hook emits the alert with session name and command; silent when nothing waits; just check passes; CHANGELOG line; docs/design/agent-host/ updated. Model: Sonnet. Out of scope: auto-answering prompts; widening any session's permissions.
