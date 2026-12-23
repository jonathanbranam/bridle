---
id: br-d723
title: Unread notice for a project's aide tells the sender to write to other projects' aides
kind: bug
created: 2026-12-23
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-23T11:34:40Z
---

## The ask

Seen 2026-12-23 11:07 UTC on dalek (daemon at 74e80d47), after comments on br-5yqt notified the bridle aide while none was running: "no aide is listening on bridle; it has written from elsewhere: send to aide@bridle-ui or aide@data-contracts or ... (m-20999@bridle and 2 more unread, 5 min)." That is wrong: aide@notes is a different session from aide@bridle. A sender who follows it sends one project its business to another project aide, against the human 12-22 rule that questions about track-web projects go to aide@track-web.

Build: for a role every project has its own session of (aide, and the unnamed advisor), the unread note says only that no such session is listening on the project and the mail waits in its inbox; it names no other project and does not ask to resend. A named session (advisor/finale) keeps the current text with the other projects. See the unread note in crates/bridle-daemon/src/server.rs (projects_of_sender, about line 1397). Also check check_local in crates/bridle-daemon/src/address.rs (about line 177): for aide and unnamed advisor it must not say "did you mean aide@other"; use the form on the design page, "no aide listens on P; an aide is per project: aide@a, aide@b". Update "Receipts and notices" in docs/design/agent-addressing.md to say the same.

Migration: none. Check: tests for the note and the refusal with aide, unnamed advisor and a named advisor; CHANGELOG; just check. Model: Sonnet. Out of scope: routing changes and the orchestrator address.
