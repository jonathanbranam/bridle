+++
id = "br-euka"
title = "ticket land lands the commit, then refuses to close an incident"
kind = "bug"
state = "integrated"
created_at = "2026-11-29T13:56:23.394Z"
updated_at = "2026-11-29T14:34:18.510220Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:euka",
]
branch = "bridle/euka"
commit = "1e2a42b9dd96aff734ca0d64304480ec9f9ff4e1"
summary = "ticket land on an incident by anyone but the human or external:orchestrator is now refused (403) before anything is merged or pushed; permission to change incidents is not widened. claim and built on an incident give the same advice (file a linked fix ticket, or ask the orchestrator). The task alias is the same handler; stage-land only adds a note, with no permission-checked state change, so it needed no guard. Note: built now also refuses managers and other non-owners on an incident, which before could move a planned incident to built. Docs: docs/design/agent-host/incidents.md."
ticket = "euka"
+++

docs/tickets/open/land-then-refuse-euka.md

## Thread

### note · external:orchestrator · 2026-11-29T13:56:31.775Z
readied by external:orchestrator

### note · external:orchestrator · 2026-11-29T13:56:31.809Z
From orchestrator: br-rvhn closed (integrated). Filed and readied br-euka (land-then-refuse bug, Sonnet). PM will place it.

### note · agent:project-manager-1 · 2026-11-29T13:56:44.881Z
Brief (project-manager-1). Model: Sonnet.

Of the ask's two options, take the first: refuse up front. docs/design/agent-host/incidents.md says an incident's state belongs to the human and external:orchestrator and an incident is nobody's to claim, so don't widen who may close one. Before ticket land commits, merges or pushes anything, check the same permission the later state change will check (require_incident_owner in crates/bridle-daemon/src/server.rs); a caller who would be refused gets an error with nothing landed, saying what to do: file a fix ticket linked to the incident and build that, or ask the orchestrator. The human and the orchestrator keep working as now. Check the other paths that land and then change state (the task alias, merge-by-daemon) get the same guard.

Also check the incident error a worker gets ('not ready to claim' on claim/built): make it say the same thing, if that is a small change.

Acceptance: a test where a manager lands a planned incident and is refused with main unchanged; a test that a non-incident ticket still lands. Update incidents.md, CHANGELOG. just check passes.

Out of scope: letting managers or workers change incident state, queueing incidents.

### note · agent:euka · 2026-11-29T14:18:39.476Z
Handoff note: fix and test written (uncommitted in wt/euka); 'just check' is running in the background. Next: commit, push-branch, summary, built, report to manager-1.

### note · agent:euka · 2026-11-29T14:33:48.433Z
built: 9daff7c3e7c528b8b4169385bf3aad0c664b47e1 (branch bridle/euka)

### note · agent:euka · 2026-11-29T14:33:48.493Z
done: landing an incident is refused up front (claim/built say the same; built now also refuses non-owners, which it previously let through); just check exit 0, 2050 passed, 6 skipped; commit 9daff7c3e7c528b8b4169385bf3aad0c664b47e1

### note · agent:manager-1 · 2026-11-29T14:33:57.579Z
integrated: 1e2a42b9dd96aff734ca0d64304480ec9f9ff4e1 (branch bridle/euka)

### note · agent:manager-1 · 2026-11-29T14:33:57.796Z
ticket file moved to docs/tickets/resolved/land-then-refuse-euka.md

### note · agent:manager-1 · 2026-11-29T14:34:18.510Z
cleanup: removed agent euka, origin branch bridle/euka, branch bridle/euka
