---
id: br-jehw
title: Ticket commands with --project must use that project's prefix, daemon and clone, not the checkout they run in
kind: fix
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-23T04:01:26Z
---

## The ask

From br-yrd3's thread (external:aide, track-web; the human via aide 2026-12-22 ~5:35 PM ET, verbatim: 'yeah that just seems like a massive problem with bridle'). Same cross-project family as agent addressing.

Seen: 'bridle ticket comment br-yrd3 --project bridle' run in the track-web checkout fails with 'the daemon's task prefix br differs from [tasks] prefix = tw'. And 'bridle ticket ready --project track-web tw-e3nx' from dalek-home's clone fails with 'no ticket with id e3nx in .../dalek-home/docs/tickets/open'.

Build: with --project given, every ticket command (comment, show, ask, answer, ready, plan, set, priority, link, resolve, watch...) uses that project's prefix and daemon, not the checkout it runs in. Where a command truly needs the target project's clone (ready reads the ticket file), find the clone through the registry (the project's daemon knows its repo), or fail saying which folder to run it in. Read how the CLI picks the prefix and the ticket file first (crates/bridle/src ticket commands, config [tasks] prefix, project registry in crates/bridle-api discovery).

Related: br-yrd3 (agent addressing), work-flow rule file-tickets-on-other-projects. Migration: none (CLI). Check: tests for comment, show, ask and ready with --project from another project's checkout; CHANGELOG; docs/design/cli.md; just check. Model: Sonnet. Out of scope: moving tickets between projects.
