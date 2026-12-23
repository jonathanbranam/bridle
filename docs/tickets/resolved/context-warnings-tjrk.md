---
id: br-tjrk
title: "Context warnings: only the session concerned gets them, role text names no numbers, thresholds can be set machine-wide"
kind: fix
created: 2026-12-23
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-23T21:20:27Z
---

## The ask

Submitted by orchestrator@vesta-home, 2026-12-23. The human approved: "I approve both. Make the updates to the settings in every project and file a ticket in Bridle." Three parts, asked for together.

1. Role text names no session context numbers. The human: "That should just say that the system will send you a warning when you are reaching your context limits, and you should respond to that warning." Fix workflow/base/roles/aide.md (about lines 149-151), advisor.md (130-133), orchestrator.md (207-209 and the ~170K handover line) and the orchestrator prime text in crates/bridle/src/commands/orchestrator.rs:19. Keep the ticket-sizing numbers (manager.md 33, rules/planning-the-queue.md): they are about sizing work, not a session limit.

2. A context warning goes only to the session it is about. The human: it goes to every advisor and the orchestrator, "a complete and utter waste of tokens". Sessions::warn in crates/bridle-daemon/src/sessions.rs also sends a copy to external:aide ("Relay once."): remove that copy (br-nkgf only reworded it). The submitter did not find how other advisors and the orchestrator get it: reproduce and fix that path (named-advisor delivery, waiters, forwarding to the home daemon). The human needs no replacement copy; add no new UI.

3. Thresholds can be set machine-wide in ~/.bridle/config.toml: [sessions] warn and [orchestrator] note_tokens / plan_tokens / handover_tokens. Config::load_with_home in crates/bridle-daemon/src/config.rs ignores them there today. A project value wins over the machine value.

Migration: none required, project settings keep working; once released, the per-project lines on vesta can go (the human reviews that). Check: a session crossing a step produces a message to that session only (test with two advisors, an aide and an orchestrator); a machine value applies where a project sets none; no role or prime text names a session context number; docs/design updated; CHANGELOG; just check. Model: Sonnet.
