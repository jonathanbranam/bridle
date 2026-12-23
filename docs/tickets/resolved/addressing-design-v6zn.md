---
id: br-v6zn
title: "Write the agent addressing design: one page for sending, receiving and replying"
kind: docs
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-23T03:44:53Z
---

## The ask

The human, 2026-12-22 ~5:36 PM ET, verbatim: 'there are several recent issues with message receipts and responses going to agents in the wrong project. We need a single design for how addressing works that is clear to all agents when sending and receiving messages.' And: 'I don't care what the form is really, but somehow the addressing of agents needs to be consistent.' And: 'messages received by an agent should clearly explain where the message came from and who to respond to'.

Write, before any code (reading and writing only, no Rust builds): docs/design/agent-addressing.md (the design, status line 'planned'), a short version (about 15 lines) in the base role files that tell agents to message others (workflow/base/roles, or one base rule they all show), the entry in docs/README.md, and a link from bridle send --help text noted for br-yrd3 to implement. The page is the single source: br-yrd3, br-rvqg and br-xgrr build to it and cite it; br-jehw is independent.

Read first: docs/design/agent-host/principals.md, docs/design/cli.md, the 'send' and 'recipients' commands in crates/bridle, wake.rs and the forwarding code in crates/bridle-daemon, and the threads of br-yrd3, br-rvqg, br-xgrr (the incident: advisor/finale in project notes seen as external:advisor/finale@vesta from track-web; replies refused to m-1896).

Decisions so far (PM, on br-yrd3's thread; the human left the form to us): the one form is <name>@<project>, project = registry name of the daemon the session listens on; the project, not the machine, decides where a session listens. Printed without the external: prefix, both accepted. Exceptions: people and machine services (human, mail, system) keep @machine, stated on the page; the orchestrator is orchestrator@<host>-home and that address must work even when its waiter is on another project (br-dg5g). Old name@machine accepted only when it resolves to exactly one session, else an error listing name@project choices, never a guess. --project <p> keeps working and means the same. Rejected: --project flag only, keeping name@machine in output, a project: prefix. Confirm or correct each against the code and say why.

The page must also cover, with examples as typed: sending (to a session in this project, another project, another machine, the orchestrator, the human); receiving (every delivered message shows the sender as name@project and a reply command that works when pasted, in wake output, inbox, message show/list and notices); replying (--reply-to routes by the sender's project, including aide on project A to the orchestrator on its home and back, the m-1896 case); watchers and 'has not read' notices (where they go, what they say when the session listens in another project); one or two worked cases from the incident. Also say what happens on an unknown or ambiguous address (the error names the right form). End with the rejected forms and the open questions, if any.

Acceptance: the page reads as one design a worker can implement and an agent can follow; every example form is checked against what the code accepts today or marked as new; the role-file text is short and links to it; CHANGELOG line (docs); just check passes. Model: Sonnet. Out of scope: any code change (br-yrd3 and the others).
