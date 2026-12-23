---
id: br-yrd3
title: "Agent addressing: name@project does not exist, name@machine misleads, and the docs don't explain it"
kind: fix
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: [br-v6zn]
related: []
resolved: 2026-12-23T04:37:06Z
---

## The ask

The human, 2026-12-22 5:32 PM ET, to the track-web aide, verbatim: 'the finale advisor is in the notes project. I still don't understand why bridle agent addressing is so poorly documented and used. advisor/finale@notes'

What happened (reported by external:aide, track-web): advisor/finale runs in project notes on vesta. On track-web's daemon it shows as external:advisor/finale@vesta (name@machine), which says nothing of its project. The aide believed it was not listening; 'bridle agent status advisor/finale --project notes' said listening. The working form, 'bridle send external:advisor/finale --project notes', was known only from a handover note.

Build:
1. Accept name@project (e.g. advisor/finale@notes) wherever the CLI takes an agent: bridle send, bridle agent status, watchers, ticket and message commands. It means the same as the name with --project <project>. Read how today's name@machine and --project are parsed first (crates/bridle/src, crates/bridle-api, docs/design/agent-host/principals.md, docs/design/cli.md) and avoid a clash with name@machine; if the two cannot be told apart by form, say how they are (machine names are in the machine registry) and what happens on a name that is both.
2. Where bridle prints an address for an agent (messages, notes, status), print the form that can be used as typed, including the project.
3. One short page on addressing (project, machine, external:, name@project): docs/design/agent-addressing.md or a section in principals.md; link it from 'bridle send --help' and from the base role files (workflow/base/roles) that tell agents to message others. Add it to docs/README.md.

Related: br-yrd3 part 2 (watcher notices reaching the right project) is a separate ticket.
Migration: none expected (CLI and docs). Check: tests for parsing and printing, including a name with / and the project form; CHANGELOG; just check. Model: Sonnet. Out of scope: renaming principals on the wire.
