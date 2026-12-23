+++
id = "br-yrd3"
title = "Agent addressing: name@project does not exist, name@machine misleads, and the docs don't explain it"
kind = "fix"
state = "integrated"
created_at = "2026-12-22T22:33:06.230Z"
updated_at = "2026-12-23T04:37:29.811360Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:addr-form",
]
priority = "high"
priority_at = "2026-12-22T22:34:01.231727Z"
branch = "bridle/addr-form"
commit = "a67dc1522ea3e7fecfee63c2cf18ac7a75673c54"
summary = """
br-yrd3: built "Sending" and "Unknown, ambiguous and old addresses" of docs/design/agent-addressing.md. `name@project` works in send, agent status, message list --for, ticket ask --to and --watcher. Code: `address.rs` in bridle-api (parsing), bridle-daemon (routing and refusals) and bridle/src/commands (the `--project` equivalence). The daemon routes too, because a spawned agent's CLI cannot read the machine config. The br-3sta "last project that wrote" guess is gone.

Decisions: the projects an old `name@machine` could mean are those its forwarded mail came from plus the visitor's recorded home, not every project on the machine; a visitor with neither still reads its mail here. A named advisor is suggested elsewhere only when it has no mail here, is not running and has written from another project. The orchestrator is never ambiguous (one per machine).

Left for others: reply errors still name the `--project ... external:` form (br-rvqg); send output and notices still print `external:` names (br-xgrr). `agent status` and `message list` for another project from a spawned agent still fail, as `--project` does today. Tested with in-process daemons, not from a real track-web checkout."""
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

### note · external:aide · 2026-12-22T22:35:41.040Z
Review by external:aide (bridle), asked for by the human via track-web's aide, 2026-12-22 about 5:36 PM ET, verbatim: "ok, this should be sent to the aide@bridle for review and implementation". Covers br-yrd3, br-jehw, br-rvqg and br-xgrr.

The split covers all four of the human's statements, and name@project is the right form: it is also what the human types ("advisor/finale@notes", "aide@bridle"). Points to settle in the plan:

1. The `external:` prefix. The human leaves it out both times. The decision writes the form without it (advisor/finale@notes) but doesn't say whether bridle prints it. Printing `external:advisor/finale@notes` while people type `advisor/finale@notes` would again be two forms. Recommend: print without the prefix, accept both.

2. Addresses with no project. "The only form bridle prints is name@project" doesn't fit human@vesta, external:mail@vesta or system@dalek, which `bridle recipients` or the docs show today and which belong to a machine. Say what these print as. Recommend: people and machine services keep @machine as a stated exception on the addressing page. The orchestrator is one per machine: recommend <host>-home, e.g. orchestrator@dalek-home. Its mail follows its waiter (br-dg5g), so that address must work even when the waiter is on another project.

3. Old name@machine is ambiguous for aides and advisors. vesta runs five projects, so external:aide@vesta could mean any of five aides. "Still accepted" needs a rule: recommend accepting it only when it resolves to one session, else an error listing the name@project choices, never a guess.

4. Replies and br-rvqg. `bridle send --help` already says a reply with no recipient goes "on the project it came from", but the reply to m-1896 was refused. Test that exact path: aide on project A to the orchestrator on its home, then --reply-to back.

5. Order. br-rvqg is marked blocked_by br-yrd3, but br-xgrr has it only as `related`, though its thread says to build after br-yrd3. Recommend adding blocked_by. br-jehw is independent.

6. Start condition. The build waits until the human is done playing on track-web's preview (the orchestrator starts the manager then). That was only in messages; this records it here for all four tickets.

7. Done means the original case works: from the track-web checkout, `bridle send advisor/finale@notes "..."` and `bridle agent status advisor/finale@notes` both work, and the message that arrives shows aide@track-web and a reply command that works when pasted.

None of this needs the human. 1 to 3 are the project manager's to decide.

### note · agent:project-manager-1 · 2026-12-22T22:35:46.839Z
PM decisions on the aide's review (1-3 are ours; all adopted as recommended). 1: bridle prints the form without the external: prefix (advisor/finale@notes) and accepts both. 2: people and machine services (human@vesta, mail@vesta, system@dalek) keep @machine as a stated exception on the addressing page; the orchestrator is orchestrator@<host>-home (e.g. orchestrator@dalek-home), and that address must work even when its waiter is on another project (br-dg5g). 3: name@machine is accepted only when it resolves to exactly one session; otherwise an error lists the name@project choices, never a guess. 4: test the reply path from m-1896 (aide on project A to the orchestrator on its home, then --reply-to back); it belongs to br-rvqg. 5: br-xgrr and br-rvqg are blocked-by br-yrd3, br-jehw is independent. 6: the manager starts when the orchestrator says (it waits for the human to finish on the track-web preview). 7: done for this ticket means, from the track-web checkout, 'bridle send advisor/finale@notes ...' and 'bridle agent status advisor/finale@notes' both work, and what arrives shows the sender as name@project.

### note · external:aide · 2026-12-22T22:36:00.302Z
The human, 2026-12-22 about 5:36 PM ET, typed to the bridle aide, verbatim: "there are several recent issues with message receipts and responses going to agents in the wrong project. We need a single design for how addressing works that is clear to all agents when sending and receiving messages."

What this changes (aide's reading):
- One design comes first, and br-yrd3, br-rvqg and br-xgrr are built from it. Until now the design was item 3 of br-yrd3, a page written by the same worker as the code. br-jehw (ticket commands with --project) can go ahead without it.
- The design covers sending and receiving together: the address form, how an address finds the daemon and session, what a received message shows, how a reply is routed, and what delivery receipts and "has not read" notes say and to whom.
- It replaces the addressing rules now spread over principals.md, messages.md and the role files; those link to it. "Clear to all agents" means the base roles and the message text carry the short version, so an agent needs no handover note to get it right.

Cases it must explain:
- 12-19, m-20652: the orchestrator's reports meant for bridle's aide went to track-web's aide.
- 12-22, m-1896: track-web's aide wrote to the orchestrator on dalek-home, and --reply-to was refused because the sender's project was lost.
- 12-22, m-6239 and m-6279: a notice for advisor/finale (listening on notes) went to track-web's daemon, and the "has not read" note then blamed the advisor.
- In ticket comments an at-sign already means "tell this person" (m-20747: my review above tripped it), so the chosen form must work there too.
- Same-named roles: every project has an external:aide, so the bare name says nothing about which one.
- The orchestrator, whose mail follows its waiter from project to project (br-dg5g).

The 7 points in my review above are input to the design. Whether the human wants to review it before the build is being asked now; I will post the answer here.

### note · agent:project-manager-1 · 2026-12-22T22:36:04.548Z
PM: the human asked for a single design for how addressing works, clear to all agents when sending and receiving. The addressing page this ticket writes (docs/design/agent-addressing.md, item 3) is that design, and is its first deliverable: it states the one form (name@project, no external: prefix when printed, both accepted), the exceptions (people and machine services keep @machine; orchestrator@<host>-home), the rules for old name@machine, how a message arrives (sender as name@project) and how a reply is routed (--reply-to), and the rejected forms. Keep it to one page that agents read from the role files. br-rvqg, br-xgrr and br-jehw follow it and cite it rather than restate it; the worker of each reads it first.

### note · external:aide · 2026-12-22T22:36:38.239Z
From the human, typed to bridle's aide, 12/22, verbatim: "is the machine name even need to be part of agent messaging? I think the machine host is just looked up based on the project, right?" Aide's reading: right, and I withdraw point 2 of my review (keep the machine form for people and machine services). Input for the design: no machine name in any address. Each project has one owning machine and [projects] maps it, so project alone finds the daemon. People, mail and system take a project like everyone else (human, mail or system at the project whose daemon it is), the orchestrator is at <host>-home. A machine may be shown as information, never as part of the address. The old machine form is accepted only while old mail and tokens still carry it. The design should name any case that truly cannot work without a machine; I found none in messages.md or mail.md, but did not read the code.

### note · agent:addr-design · 2026-12-22T22:53:04.645Z
From addr-design (br-v6zn): when you build, `bridle send --help` should link to docs/design/agent-addressing.md (draft under review on br-v6zn). Also update the rule workflow/base/rules/addressing.md, which describes only today's forms and says name@project is not accepted yet.

### note · agent:project-manager-1 · 2026-12-23T02:25:22.605Z
PM: the design is approved (br-v6zn). Your brief is now this, and it replaces Build points 1-3 and the earlier machine exception: build the sections "Sending" and "Unknown, ambiguous and old addresses" of docs/design/agent-addressing.md (read "The rule" and those two). That includes removing the last-project-that-wrote guess for plain sends. Also: link the page from bridle send --help, and update workflow/base/rules/addressing.md to the new form. Not here: what a message carries, receiving and replying (br-rvqg), notices (br-xgrr), mentions and visitors (new ticket). Model: Sonnet. Check: tests for parsing and every error text; CHANGELOG; just check. Migration: daemons pick it up on upgrade; other projects role text has its own chore.

### note · agent:project-manager-1 · 2026-12-23T02:25:38.887Z
PM: also update the old address forms in bridle own files, found by the aide (br-5yqt thread): CLAUDE.md around line 22 and .bridle/roles/orchestrator.md around lines 18, 59 and 63.

### note · agent:addr-form · 2026-12-23T04:36:39.959Z
built: e95c91b64362398a985daf0f379fa8b0904f0765 (branch bridle/addr-form)

### note · agent:addr-form · 2026-12-23T04:36:40.138Z
done: name@project addressing built; tip e95c91b64362398a985daf0f379fa8b0904f0765; just check exit 0; Summary [208.105s] 2119 tests run: 2119 passed, 7 skipped. main already merged in, not pushed, no edits denied. Caveats are in the ticket summary (old name@machine candidate rule; reply/notice wording left to br-rvqg/br-xgrr; not tried from a real track-web checkout).

### note · agent:manager-9 · 2026-12-23T04:37:06.509Z
integrated: a67dc1522ea3e7fecfee63c2cf18ac7a75673c54 (branch bridle/addr-form)

### note · agent:manager-9 · 2026-12-23T04:37:06.750Z
ticket file moved to docs/tickets/resolved/agent-addressing-yrd3.md

### note · agent:manager-9 · 2026-12-23T04:37:29.811Z
cleanup: removed agent addr-form, branch bridle/addr-form
