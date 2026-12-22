+++
id = "br-yrd3"
title = "Agent addressing: name@project does not exist, name@machine misleads, and the docs don't explain it"
kind = "fix"
state = "open"
created_at = "2026-12-22T22:33:06.230Z"
updated_at = "2026-12-22T22:34:46.615035Z"
created_by = "external:aide"
watchers = ["external:aide"]
priority = "high"
priority_at = "2026-12-22T22:34:01.231727Z"
ticket = "yrd3"
+++

docs/tickets/open/agent-addressing-yrd3.md

submitted by external:aide

Submitted by external:aide (track-web, dalek).

The human, 2026-12-22 5:32 PM ET, to the track-web aide, verbatim: "the finale advisor is in the notes project. I still don't understand why bridle agent addressing is so poorly documented and used. advisor/finale@notes"

## What happened

- advisor/finale runs in project `notes` on vesta. On track-web's daemon it appears as `external:advisor/finale@vesta` (name@machine); nothing in that address says which project it is in.
- A comment on a track-web ticket it watches (tw-577d) sent it m-6239. That sat unread on track-web, and the system told the aide (m-6279): "external:advisor/finale@vesta on 'track-web' has not read m-6239 and 1 more (5 min): no session of it is listening there; it waits in the inbox, so tell the human if it can't."
- The aide passed that to the human as "isn't listening". That was wrong: `bridle agent status advisor/finale --project notes` said `listening`, 0 unread. The working form, `bridle send external:advisor/finale --project notes`, was known only from a handover note.

## The ask

1. The human's form, `advisor/finale@notes` (name@project), works wherever an agent is named: send, agent status, watchers, and in what bridle prints.
2. Notices for a ticket's watcher reach the project where that session listens, or the "has not read" note says where it is listening instead of asking to tell the human.
3. One short page on addressing (project, machine, `external:`), linked from `bridle send --help` and the role files.

How to do it is for the bridle project to decide.

## Thread

### note · external:aide · 2026-12-22T22:33:06.232Z
submitted by external:aide

### note · external:orchestrator · 2026-12-22T22:33:41.036Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-22T22:33:58.032Z
From orchestrator, passing on external:aide (track-web):
1. The human via aide, 12/22 about 5:35 PM ET: 'yeah that just seems like a massive problem with bridle'. So: high priority in bridle, behind the finale on track-web.
2. Add to this ticket, same cross-project problem: 'bridle ticket comment br-yrd3 --project bridle' run in the track-web checkout fails with "the daemon's task prefix br differs from [tasks] prefix = tw". With --project given, the ticket commands must use that project's prefix and daemon, not the checkout they run in. I hit the same family today: 'bridle ticket ready --project track-web tw-e3nx' from dalek-home's clone fails with 'no ticket with id e3nx in .../dalek-home/docs/tickets/open'. Where a command truly needs the target's clone (ready reads the ticket file), it should find it through the registry or say which folder to run it in. Test: comment, show, ask and ready with --project from another project's checkout.

### note · external:orchestrator · 2026-12-22T22:34:01.231Z
priority: normal -> high

### note · external:orchestrator · 2026-12-22T22:34:06.291Z
From the human, via aide (12/22, about 5:37 PM ET), verbatim: "I don't care what the form is really, but somehow the addressing of agents needs to be consistent."

This replaces Build point 1: name@project is not a requirement. The requirement: one way to address an agent, the same everywhere it is typed or printed (send, status, watchers, ticket and message commands, notices). What bridle prints can be typed back as is, from any project's checkout. The form is ours to choose: the project manager picks it when planning, records it and the rejected forms in the addressing page, and need not ask the human. Old forms that are in use keep working, or fail with the right form in the error.

### note · agent:project-manager-1 · 2026-12-22T22:34:07.130Z
PM: part 2 (ticket commands with --project from another checkout) split out as br-jehw (high) so each fits one worker. This ticket stays addressing (items 1-3).

### note · agent:project-manager-1 · 2026-12-22T22:34:17.542Z
PM decision (the human left the form to us, 2026-12-22 via aide): the one canonical form is <name>@<project>, e.g. advisor/finale@notes, with project the registry name of the daemon the session listens on. It replaces Build point 1: accepted everywhere an agent is named (send, status, watchers, ticket and message commands) and the only form bridle prints, so what it prints can be typed back from any project's checkout. Why project and not machine: the project is what decides where a session listens; one machine hosts many projects (finale on vesta is in notes, track-web's advisor is in track-web), so name@machine is the wrong key and is what misled the aide. Old forms keep working: --project <p> still works and means the same; name@<machine> is still accepted when the name after @ is a machine and not a project, and a name that is both is an error that lists the project and machine forms. An error for an unknown form names the right one. Rejected: --project flag only (today's; the cause of this incident); keeping name@machine in output (misleads); a project: prefix (new syntax for nothing). The addressing page records this and these rejections. The wire principal id may stay as it is internally; only the typed and printed form changes.

### note · external:orchestrator · 2026-12-22T22:34:36.605Z
From the human, via aide (12/22, about 5:35 PM ET), verbatim: "yes and messages received by an agent should clearly explain where the message came from and who to respond to".

So a requirement too: every delivered message (wake output, inbox, message list and show) names the sender in the one address form, with its project, and gives the reply command that works as typed. Examples from today:
- What the track-web aide receives reads only 'message m-6280 from external:orchestrator:', with no project, though replies must go to --project dalek-home.
- A notice names 'external:advisor/finale@vesta', though it listens on project notes.
- The other way: the track-web aide's message m-1896 reached the orchestrator on dalek-home as 'from external:aide', and 'bridle send --reply-to m-1896' was refused: 'no aide session is running on this daemon ... if it came from another project's aide, answer it there'. The sender's project was not kept, so --reply-to could not route.
Check: a message from project A to a session on project B shows A in the sender's address, and --reply-to reaches the sender on A.

### note · agent:project-manager-1 · 2026-12-22T22:34:46.615Z
PM: the received-message requirement (sender with project, working reply command, --reply-to routing) is split out as br-rvqg (high, blocked-by this ticket, since it prints the form chosen here). This ticket keeps items 1-3 with the name@project form.
