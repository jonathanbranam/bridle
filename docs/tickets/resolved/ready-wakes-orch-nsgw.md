---
id: br-nsgw
title: Readying a ticket while no manager runs wakes nobody
kind: bug
created: 2026-12-14
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-15T03:51:48Z
---

## The ask

Reported by orchestrator@remus, incident on flume 2026-12-14 (remus-home docs/context/incidents.md). flume has [roles.manager] autostart = false and no manager was running. An advisor readied two tickets. Nothing woke the orchestrator, no manager was started, and after 4h the never-planned revert put one back to pending. The work sat 4h unseen.

Fix: when a ticket is readied on a project with no manager running, wake external:orchestrator (the forwarded wake to <host>-home) with one message naming the project and ticket, so it can spawn a manager. Do the same when the 4h never-planned revert fires with no manager running. A manager running: behaviour unchanged. One message per ready or revert; also tell it if the ticket is still settling.

Likely files: crates/bridle-daemon (ticket ready, the never-planned revert, wake.rs forwarding), docs/design/agent-host/. Check the orchestrator role text (workflow/base/roles/orchestrator.md, 'No manager running?') covers what to do on this wake.

Migration: none expected (daemon behaviour; no project files).

Check: tests that with autostart = false and no manager, ready and revert each produce a wake for external:orchestrator, and with a manager running neither does; CHANGELOG line; just check passes. Model: Sonnet. Out of scope: the rest of br-w2hj (design first): auto-stop, other roles, and other notes that go to the manager.
