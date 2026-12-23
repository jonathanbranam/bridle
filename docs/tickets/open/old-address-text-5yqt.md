---
id: br-5yqt
title: Update other projects role text and rules that use the old agent address forms
kind: chore
created: 2026-12-23
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: [br-rvqg]
related: []
---

## The ask

The human, 2026-12-22 about 9:24 PM ET, to the bridle aide, verbatim: "I am good with this, we will probably need help updating other projects with any local role text that uses the old format."

Goal: every project bridle runs uses the address form in docs/design/agent-addressing.md (name@project) in its own role files and rules. This is the migration plan for that design.

Steps, after br-yrd3 and br-rvqg have landed and the daemons run them:
1. For each project in the registry, look through its .bridle role files and rules and its CLAUDE.md for the old forms: name@machine, external: names with --project, and bare orchestrator. Read only.
2. For each project with hits, submit a ticket on it (bridle ticket submit --project) listing the lines and the new form. The change lands there only with the human review (rule existing-projects).
3. Report here which projects had nothing to change.

Old forms keep working where they mean one session, so nothing breaks while this waits. Owner: the orchestrator, or an agent it names; a bridle worker does not edit other projects. Model: Haiku. Out of scope: bridle base role text (br-yrd3 does that) and any automatic rewrite of project files.
