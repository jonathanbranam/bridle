---
id: br-wers
title: Orchestrator stops idle managers itself; drop the ask-the-human contradiction in the role
kind: fix
created: 2026-12-10
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-10T02:25:56Z
---

## The ask

The human, 2026-12-09 (to flume's aide, verbatim): 'This whole stopping the manager thing business is ridiculous. Can't the orchestrator stop the manager? He should be able to, and if not, then let's fix that.' And, approving the direction: 'Yeah, great. That sounds like the right solution. As much as possible, the orchestrator should have kind of broad administrative powers. I've discussed splitting the orchestrator into an admin and an orchestrator role, but it seems rather excessive. We'll just keep it as is for now.'

Today workflow/base/roles/orchestrator.md says both to stop a manager once the project is idle (~l.140) and, under 'Only the human can', that auto mode refuses 'bridle agent stop' and 'rm', so ask through aide (~l.226). On remus, 2026-12-10 00:03 UTC, 'BRIDLE_PROJECT=flume bridle agent stop manager-2' from the orchestrator session worked.

Build: in the orchestrator role, drop 'stop' from 'Only the human can' and make stopping an idle manager, or one past its context threshold with nothing running, the orchestrator's job: it does it and tells the aide in one line, no asking. 'bridle agent rm' stays with the human. Check the orchestrator session's permission settings that bridle writes or ships (grep 'agent stop' / the session settings) and allow 'bridle agent stop' there if anything denies or omits it. Update docs/design that repeat the old text. If a refusal still happens on some machine, say so on the thread.

Migration: role text reaches projects by the normal base workflow; if session settings change, say how existing machines get them.

Acceptance: role text has no contradiction; CHANGELOG line; just check. Model: Haiku (Sonnet only if the settings need code). Out of scope: the daemon stopping idle managers on its own; splitting the orchestrator role; granting 'agent rm'.
