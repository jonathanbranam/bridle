+++
id = "br-euka"
title = "ticket land lands the commit, then refuses to close an incident"
kind = "bug"
state = "claimed"
created_at = "2026-11-29T13:56:23.394Z"
updated_at = "2026-11-29T14:18:39.476889Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:euka",
]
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
