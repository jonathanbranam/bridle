---
id: br-rvqg
title: Delivered messages name the sender with its project and a reply command that works
kind: fix
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: [br-yrd3, br-v6zn]
related: []
resolved: 2026-12-23T06:01:08Z
---

## The ask

From br-yrd3's thread (the human via aide, 2026-12-22 ~5:35 PM ET, verbatim): 'yes and messages received by an agent should clearly explain where the message came from and who to respond to'.

Build, using the one address form chosen on br-yrd3 (name@project): every delivered message (wake output, bridle inbox, message list and show) names the sender in that form with its project, and gives the reply command that works as typed from any checkout. Today's failures: the track-web aide receives only 'message m-6280 from external:orchestrator:' with no project, though the reply must go to --project dalek-home; a notice names 'external:advisor/finale@vesta' though it listens on project notes; and the track-web aide's m-1896 reached the orchestrator on dalek-home as 'from external:aide', and 'bridle send --reply-to m-1896' was refused ('no aide session is running on this daemon ... if it came from another project's aide, answer it there') because the sender's project was not kept, so --reply-to could not route. Keep the sender's project with the message (wire change in crates/bridle-api/src/types.rs and the daemon and clients together; old messages without it keep working) and make --reply-to route by it.

Files likely: crates/bridle-api/src/types.rs, crates/bridle-daemon (message store, forwarding, wake output), crates/bridle (inbox, message, send), docs/design/cli.md and agent-host/.
Related: br-yrd3 (the address form; build after it), br-xgrr, br-n8eg (earlier reply_to fix). Migration: stored messages lack the project; show them as today. Check: a message from project A to a session on project B shows A in the sender address and --reply-to reaches the sender on A; CHANGELOG; just check. Model: Sonnet.
