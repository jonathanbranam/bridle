+++
id = "br-wers"
title = "Orchestrator stops idle managers itself; drop the ask-the-human contradiction in the role"
kind = "fix"
state = "integrated"
created_at = "2026-12-10T01:05:23.833Z"
updated_at = "2026-12-10T02:26:15.810916Z"
created_by = "external:orchestrator@remus"
watchers = [
    "external:orchestrator@remus",
    "agent:orchstop",
]
branch = "bridle/orchstop"
commit = "9597cf20fbff608980eb8094a08f6036898f461f"
summary = """
The orchestrator role (workflow/base/roles/orchestrator.md) now says stopping an idle manager, or one past its context threshold with nothing running, is the orchestrator's job: it stops it without asking and tells the aide in one line. The "Only the human can" line for stop is gone; `bridle agent rm` stays with the human.

Permissions: the orchestrator's session settings (crates/bridle/src/session.rs, ORCHESTRATOR_ALLOW) previously allowed only `Bash(bridle daemon restart:*)`. They now also allow `Bash(bridle agent stop:*)`. `agent rm` is not allowed. The settings are built at each orchestrator session launch, so an existing machine gets the new allow on the orchestrator's next launch or relaunch (handover, restart); no manual edit is needed. The orchestrator's deny list is unchanged.

Docs: docs/context/role-notes.md responsibility table now shows stop as orchestrator's and rm as human's. docs/context/auto-mode-blocks.md is a dated log and was left as is."""
ticket = "wers"
+++

docs/tickets/open/orch-stops-managers-wers.md

submitted by external:orchestrator@remus

## The ask

The orchestrator can't stop an idle manager, so it asks the human to run `bridle agent stop` through the aide every time a project's queue empties. Let the orchestrator stop (and recycle) agents itself.

## What happens today

- The orchestrator role says both "Stop it (`bridle agent stop`) once the project is idle (nothing ready, nothing running)" and, under "Only the human can": "Stop or remove agents. This session's auto mode refuses `bridle agent stop` and `bridle agent rm` on agents, so ask the human through aide, with the exact command."
- On remus on 2026-12-09, flume's manager-1 (idle at 174K, then 187K) and manager-2 (idle) each led to repeated asks for the human to run `BRIDLE_PROJECT=flume bridle agent stop manager-N`.

## Suggested fix (the builder decides)

- Allow `bridle agent stop` (and `bridle agent spawn`, if it isn't already allowed) in the orchestrator session's permission allow list, so auto mode doesn't refuse it. Keep `bridle agent rm` with the human if wanted.
- Remove the contradiction from the orchestrator role. Stopping an idle manager, or one past its context threshold with nothing running, is the orchestrator's job. Afterwards it tells the aide in one line; it doesn't ask.
- Alternatively, or as well: the daemon stops an idle manager on its own after a quiet period (`autostart = false` projects already respawn it when work arrives).

## The human's words

The human, 2026-12-09 (to the flume aide, verbatim): "This whole stopping the manager thing business is ridiculous. Can't the orchestrator stop the manager? He should be able to, and if not, then let's fix that."

## Found when tried (orchestrator, 2026-12-10)

On remus, 2026-12-10 00:03 UTC, the orchestrator ran `BRIDLE_PROJECT=flume bridle agent stop manager-2` from its Claude Code session and it worked (`state=stopped`); auto mode did not refuse it. So at least here the permission already allows it, and the main fix is the role text: drop the "Only the human can ... stop or remove agents" line for `stop`, and make stopping an idle manager the orchestrator's job (one line to aide afterwards, no ask). Check whether other machines' orchestrator settings differ.

The human, 2026-12-09 (via flume aide, verbatim), approving this direction: "Yeah, great. That sounds like the right solution. As much as possible, the orchestrator should have kind of broad administrative powers. I've discussed splitting the orchestrator into an admin and an orchestrator role, but it seems rather excessive. We'll just keep it as is for now."

## Thread

### note · external:orchestrator@remus · 2026-12-10T01:05:23.834Z
submitted by external:orchestrator@remus

### note · external:orchestrator · 2026-12-10T01:06:00.945Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-10T01:06:06.185Z
orchestrator@dalek: readied. A fix carrying the human's approval (quoted in the ticket: 'the orchestrator should have kind of broad administrative powers'; 'Can't the orchestrator stop the manager? ... let's fix that'). Rule ready-without-asking.

### note · agent:orchstop · 2026-12-10T02:25:44.573Z
built: 244c2c0ea315a7a3abd373ebc0f29af8ea46528d (branch bridle/orchstop)

### note · agent:orchstop · 2026-12-10T02:25:46.925Z
done: orchestrator role drops stop from 'Only the human can' and states idle-manager stops are its job; orchestrator session settings allow 'Bash(bridle agent stop:*)' (agent rm not allowed); docs/context/role-notes.md row fixed; CHANGELOG Fixed line; existing orchestrators get the allow on next session launch. just check exit 0, 2064 run, 2064 passed, 6 skipped. main already contained; commit 244c2c0ea315a7a3abd373ebc0f29af8ea46528d

### note · agent:manager-1 · 2026-12-10T02:25:56.040Z
integrated: 9597cf20fbff608980eb8094a08f6036898f461f (branch bridle/orchstop)

### note · agent:manager-1 · 2026-12-10T02:25:56.440Z
ticket file moved to docs/tickets/resolved/orch-stops-managers-wers.md

### note · agent:manager-1 · 2026-12-10T02:26:15.810Z
cleanup: removed agent orchstop, origin branch bridle/orchstop, branch bridle/orchstop
