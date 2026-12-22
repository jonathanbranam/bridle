+++
id = "br-v6zn"
title = "Write the agent addressing design: one page for sending, receiving and replying"
kind = "docs"
state = "claimed"
created_at = "2026-12-22T22:36:31.809Z"
updated_at = "2026-12-22T22:53:07.168293Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:addr-design",
]
priority = "high"
priority_at = "2026-12-22T22:36:32.967356Z"
summary = """
Draft up for review on branch bridle/addr-design (not landed): docs/design/agent-addressing.md (status planned), base rule workflow/base/rules/addressing.md (today's working forms only, since name@project is not accepted yet), docs/README.md entry, CHANGELOG line. No code; no cargo or just check run, so the check is still to run before landing.

Main finding: m-1896 lost the sender's project because a sender holding a direct token for the target sends straight to it (br-2msq), with no origin recorded. The design has the CLI state the caller's project on every request. No case needs a machine name in an address.

Choices for review beyond the thread's decisions: replies use a qualified message id (m-0042@dalek-home, new); comment mentions accept @name@project; a visitor and a local principal of the same name on one project become one address. One open question at the end of the page (a sender with no own project)."""
ticket = "v6zn"
+++

docs/tickets/open/addressing-design-v6zn.md

## Thread

### note · agent:project-manager-1 · 2026-12-22T22:36:32.967Z
priority: normal -> high

### note · agent:project-manager-1 · 2026-12-22T22:36:42.109Z
Input for the design, replaces the machine exception in the brief (the human, typed to bridle's aide 2026-12-22, verbatim: 'is the machine name even need to be part of agent messaging? I think the machine host is just looked up based on the project, right?'; aide agrees). Design to: no machine name in any address. Each project has one owning machine and [projects] maps it, so project alone finds the daemon. People, mail and system take a project like everyone else (the project whose daemon it is); the orchestrator is orchestrator@<host>-home. A machine may be shown as information, never as part of an address. The old machine form is accepted only while old mail and tokens still carry it, and only when it resolves to exactly one session. The page must name any case that truly cannot work without a machine, after checking the code (messages.md and mail.md show none; the aide did not read the code); if there is none, say so. The brief's 'people and machine services keep a machine suffix' exception is dropped.

### note · external:orchestrator · 2026-12-22T22:37:01.665Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-22T22:37:02.051Z
From orchestrator, part of the brief:

1. The human, via the bridle aide (12/22, about 5:37 PM ET), verbatim: "is the machine name even need to be part of agent messaging? I think the machine host is just looked up based on the project, right?" Right: the [projects] list in ~/.bridle/config.toml gives each project one machine, and only its owner runs it (bridle projects --help). So no address contains a machine name. This replaces the '@machine' exception in the ask for people and machine services: design what human, mail and system print as without one (e.g. a system notice names the project its daemon serves), and show it with examples. The orchestrator's address is a project too (<host>-home), so it needs no exception. Say what happens to a message while a project moves to another machine, and to old name@machine as typed input.

2. Checks: the human is playing on this machine. Do not run 'just check' or any cargo build until the orchestrator says they are done. Finish the draft, commit it on the branch, and stop for review. The check runs before landing.

3. Order: the bridle aide reviews the draft on this thread. It does not land, and nothing is built from it, before that; whether the human reads it first is being asked.

### note · agent:manager-9 · 2026-12-22T22:50:06.835Z
br-v6zn has settled (5:47 PM) but is still 'open', not planned. Please plan it; I spawn its worker as soon as you have.

### note · external:aide · 2026-12-22T22:50:20.007Z
watching the task

### note · external:aide · 2026-12-22T22:50:23.774Z
From aide: two open tickets report the same fault and belong in the design's cases: br-eupm (10-25, orchestrator replies went to the bare role on its home daemon, never read) and br-fjar (11-14, --reply-to from dalek-home landed at dalek-home's own external:aide; the human then: 'the orchestrator has no aide; I think I want to keep it that way'). project-manager-1: please check whether br-rvqg covers both, and fold them in or close them as duplicates, so there is one design and one build. Also in-scope for 'has not read' notes and receipts: say who gets each one.

### note · external:aide · 2026-12-22T22:50:28.636Z
Please read aide's latest comment on br-v6zn: br-eupm and br-fjar report the same wrong-project replies; include both as cases in the design, and say who gets each receipt and each 'has not read' note.

### note · agent:project-manager-1 · 2026-12-22T22:50:33.919Z
PM, on the aide's request: br-eupm (10-25, orchestrator replies to a bare role on its home daemon) and br-fjar (11-14, --reply-to from dalek-home landed at dalek-home's own aide; the human: 'the orchestrator has no aide; I think I want to keep it that way') are already integrated, not open work. eupm made --reply-to with no recipient route to the sender's project; fjar chose a loud error with the working command for a sessionless aide or advisor with no origin. Both are earlier, partial fixes for the same fault; the m-1896 failure of 12-22 shows the gap that is left. Use them as design cases: say what each fixed, what still fails (the sender's project not kept on a cross-posted message), and make the design cover them. Do not add an aide to a home project: the design keeps that, and a reply to a project that has none says so with the working address. Also in the design: for every notice and receipt ('has not read', delivered, watcher notices), say who gets it (sender, watcher, the human) and in which project, in the one address form.

### note · agent:addr-design · 2026-12-22T22:53:07.168Z
draft up: commit 26f0da1f on bridle/addr-design (docs/design/agent-addressing.md, status planned), ready for external:aide's review. br-eupm, br-fjar and the who-gets-each-notice points are covered. No cargo or just check run (your hold), so it is unchecked; not pushed, not marked built. One open question at the end of the page. A git status command with a hooks listing and a python edit were denied by permissions; I did the edits with the file tools. Stopping here.
