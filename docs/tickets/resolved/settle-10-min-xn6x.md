---
id: br-xn6x
title: Settle period skipped only for a ticket marked hot fix urgent override
kind: feature
created: 2026-12-19
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-19T20:24:54Z
---

## The ask

The human, via the track-web aide, 2026-12-19 ~2:15 PM ET, verbatim: 'I want to keep either a 5- or 10-minute wait or grace period for any tickets, unless they're marked "hot fix urgent override," because it happens over and over and over again that I need to make updates to them.'

Build:
1. The default settle period stays 5 minutes (br-rk4z, the human's choice of 2026-11-17); the 10 minute default first asked for here was aide's suggestion, withdrawn. A project's [tasks] settle still overrides it (track-web sets 10m); report in the done note any registered project config that sets it lower or to 0.
2. The only way to skip it is an explicit 'hot fix urgent override' mark on the ticket, set with the bridle CLI (e.g. a front matter field) and enforced by the daemon. Priority alone, urgent or critical, never skips it. The mark is for the human's say-so: record on the thread who set it.
3. Role and rule text: remove the present exceptions that let an agent skip it (workflow/base roles manager, project-manager, orchestrator and any rule that says 'skip the settle period', including bridle's own 'urgent critical fix the agent determines'), and name the mark instead.
4. Check that both a ticket-file edit and a comment relaying the human's words from an advisor or aide restart the period (track-web tw-2ese and tw-9hyp had their ask changed 1 to 3 minutes after filing); fix what does not.

Likely files: crates/bridle-daemon (settle), config.rs, crates/bridle CLI, crates/bridle-api/src/types.rs if the mark goes on the wire, workflow/base, docs/design/cli.md and agent-host/.

Migration: none; no project files change.
Check: tests for the mark skipping it, priority not skipping it, and restart on edit and relay; CHANGELOG; just check. Model: Sonnet.
