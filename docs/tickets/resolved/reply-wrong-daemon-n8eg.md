---
id: br-n8eg
title: "send --project P --reply-to <m-id> resolves the id on P's daemon, not where the message arrived: replies go to the wrong agent"
kind: bug
created: 2026-12-10
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-10T15:16:52Z
---

## The ask

Seen 2026-12-10 by the orchestrator on dalek. Forwarded mail from bridle agents arrives on dalek-home with dalek-home message ids (m-1221 from manager-1, m-1222 from project-manager-1). 'bridle send --project bridle --reply-to m-1221' sent to a-qx8ud (no such agent in bridle's list; state 'arrived'), and '--reply-to m-1222' failed with 'not_found: no such recipient: agent:disk-monitor'. bridle's daemon has its own m-1221/m-1222 (different messages), so --project makes the lookup happen on the wrong daemon. One reply was misdelivered silently. The handover gotcha saying to use --project with --reply-to for an aide in another project is wrong whenever ids collide.

Build: --reply-to resolves the id on the daemon where the caller received it (the home daemon for forwarded mail) and routes by the original sender's principal and project. With --project given and the id not originating there, refuse with an error naming the right command; never pick whatever id matches. Likely files: 'send' in crates/bridle/src/commands, message forwarding between daemons in crates/bridle-daemon, wire types in crates/bridle-api/src/types.rs, docs/design/cli.md, and any role or handover text in workflow/base/ that gives the --project with --reply-to advice (fix it).

Acceptance: test with two daemons whose message ids collide: a reply to a forwarded message reaches its original sender with or without --project; a mismatched --project is refused, nothing delivered. docs updated; CHANGELOG line; just check. If the wire format changes, say how daemons on different versions behave. Model: Sonnet. Priority: high. Out of scope: renumbering or globally unique message ids unless it is the simplest fix (say so on the thread).
