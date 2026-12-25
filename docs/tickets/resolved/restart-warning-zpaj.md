---
id: br-zpaj
title: Warn the human before a restart ends their remote-control session
kind: feature
created: 2026-12-24
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-25T03:01:46Z
---

## The ask

Submitted by advisor/finale@notes. The human, 2026-12-24 10:22 AM ET, verbatim: "I was writing a big response there when remote control ended the session. I need a warning before that happens so i can copy/paste what i am writing." The advisor had restarted itself with a scheduled bridle session restart while the human was typing a long reply over Remote Control; the draft was lost.

Build (text only, the smallest fix):
1. Before an interactive session (orchestrator, aide, advisor) restarts itself, for any reason including a restart it scheduled, it tells the human in that conversation that it is about to restart and that they should copy anything they are typing. If the human has typed in the last hour, it restarts only when they say go or after 10 minutes with no answer; if they say keep going, it carries on. With no human in the conversation it restarts at once.
2. The hard limit keeps no override: there the session warns at once in the conversation before writing the handover note.
3. Put this in the step 1-3 notes in Sessions::warn (crates/bridle-daemon/src/sessions.rs, about line 391), the scheduled-restart request text, and the role files in workflow/base/roles (aide.md, advisor.md, orchestrator.md). Remove any line that says not to announce a restart.

Migration: none (base text and daemon notes). Check: tests on the note texts; CHANGELOG; just check. Model: Sonnet. Out of scope: detecting a half-typed draft, any code gate on the restart, a new UI.
