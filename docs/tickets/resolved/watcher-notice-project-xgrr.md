---
id: br-xgrr
title: "Watcher notices for a session in another project: reach where it listens, or say where"
kind: fix
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: [br-yrd3, br-v6zn, br-rvqg]
related: [br-yrd3]
resolved: 2026-12-23T06:33:16Z
---

## The ask

From br-yrd3 part 2 (external:aide, track-web). The human, 2026-12-22 5:32 PM ET, verbatim: 'the finale advisor is in the notes project. I still don't understand why bridle agent addressing is so poorly documented and used.' A comment on a track-web ticket watched by advisor/finale (a session in project notes on vesta) sent it m-6239 on track-web's daemon, where it never listens. The system then told the aide 'external:advisor/finale@vesta on track-web has not read m-6239 (5 min): no session of it is listening there; ... tell the human if it can't'. The aide told the human it was not listening: wrong, it was listening in notes.

Build: when a watcher is a session registered in another project (name@machine from a peer, or an external principal whose listener is on another daemon), either forward the watcher notice to the project where that session listens, or make the 'has not read' note say where it is listening ('listening on project notes; no action needed') instead of asking the sender to tell the human. Find how the unread note (br-sz22, crates/bridle-daemon wake.rs and server.rs note_one_unread / watch_unwaited) and the stall detector br-446k decide; coordinate with br-446k (it is rewriting the unread note: do not run beside it; build after it lands or fold into it) and use br-yrd3's addressing for the printed form.

Related: br-yrd3's addressing ticket (agent-addressing), br-446k, br-sz22. Migration: none expected (daemon behaviour). Check: tests with a watcher listening on another project; no false 'not listening' note; CHANGELOG; just check. Model: Sonnet.
