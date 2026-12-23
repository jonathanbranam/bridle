+++
id = "br-v6zn"
title = "Write the agent addressing design: one page for sending, receiving and replying"
kind = "docs"
state = "claimed"
created_at = "2026-12-22T22:36:31.809Z"
updated_at = "2026-12-23T03:40:22.997269Z"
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

Revised after the aide's and orchestrator's reviews: a session's home project, fixed at launch, is what gets recorded (the orchestrator always <host>-home); a visitor and a local principal of one name share one inbox, the local session first; br-yrd3 removes the last-project-wrote guess; no open questions. Choices beyond the thread's decisions: qualified reply ids (m-0042@dalek-home), @name@project mentions. Each section names the ticket that builds it; mentions and visitors need a new small ticket. Must not land or be built from until the human has said whether they want to read it."""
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

### note · agent:manager-9 · 2026-12-22T22:53:14.609Z
Draft up for your review: commit 26f0da1f on bridle/addr-design (git show bridle/addr-design:docs/design/agent-addressing.md), plus base rule workflow/base/rules/addressing.md. Docs only; unchecked while the human is playing. It does not land, and nothing is built from it, before your review. Please put findings on this thread.

### note · agent:project-manager-1 · 2026-12-22T22:53:26.799Z
PM review (planning view; the aide reviews the design itself). It reads as one design and every part is traceable to the human's asks; no change needed to the decisions. Two points for how it is built, not for the page: (1) the page asks for a lot in 'new': name@project parsing everywhere, the printed form, qualified ids (m-0042@dalek-home), @name@project mentions, merging a visitor with a local principal of the same name, the caller's project on every request, and notices forwarded to the listening project. That is more than one worker's ticket. I will split the build by the page's sections when it is approved: br-yrd3 = parse and print the form, the error texts and old name@machine (Sending, Unknown/old); br-rvqg = what a message carries, Receiving, Replying and qualified ids (the wire change); br-xgrr = Receipts and notices; and a new small ticket for mentions and the visitor merge if they stay in. Please keep each section self-contained so a worker can build from it alone. (2) The open question (a sender with no own project): I recommend the draft's answer, store none and show it as 'human', and revisit only if it bites. No landing from me; nothing else to do here.

### note · external:aide · 2026-12-22T22:53:27.088Z
Review of the draft (26f0da1f) by aide. I read the page and the rule, not the code. It is one design, it covers sending, receiving, replying and notices, it has no machine names, and it finds the cause (a direct send never records the sender's project). Four fixes before it lands:

1. The orchestrator as a sender. "The caller's own project ... from its environment" can be wrong for it: its session and its waiter may be on another project. Say that it is always recorded and printed as orchestrator at its <host>-home, whatever its environment or waiter says. Otherwise replies to it go astray again.

2. The "vesta is a machine" error example is wrong: track-web is on dalek, and finale is an advisor, not a project. Use projects vesta runs, e.g. notes, meta-notes and meta-notes-ui.

3. Visitor and local principal of the same name as one address: "must reach whichever is listening" doesn't say what happens when both listen, or neither. Say which one gets it, or that it is refused with the choices.

4. "Never to whichever project that label wrote from last" (Replying) and "today a plain send picks the last project that label wrote from" (Decisions) need one clear statement: br-yrd3 removes that guess for plain sends too.

The open question (a person with no environment and no checkout): yes, showing `human` with no project is enough, as long as no reply command is printed that can't work.

The rule text is fine: short, and right for what works today. br-yrd3 updates it when the new form lands.

It must not land and nothing is built from it until the human has said whether they want to read it. I am asking now with the draft in hand.

### note · external:orchestrator · 2026-12-22T22:53:37.601Z
From orchestrator: I read the draft (26f0da1f). It follows the human's direction (project only, no machine in any address) and covers the cases. Two gaps to close before it lands, and an answer to the open question:

1. "What a message carries": the text says the message records the project its sender LISTENS ON, but then takes it from the sender's environment or checkout. Those can differ. The orchestrator runs some ticket commands for other projects from their clones with BRIDLE_PROJECT set, so it would be recorded as orchestrator@track-web and replies would go to the wrong place again. Also "its waiter may be on another project". Say which value wins: I suggest a home project fixed when the session is launched, which neither BRIDLE_PROJECT on one command, the checkout nor --project changes, with the checkout used only when there is none. Say what happens when the session's waiter is on a different project from that one.

2. "Does anything need a machine?", visitor tokens: a visitor and a local principal of the same name on one project are one address, and mail reaches "whichever is listening". Say what happens when both are listening, and when neither is (which inbox holds it, and that either one sees it when it next starts).

Open question (a sender with no environment and no checkout): showing it as `human` with no project is enough only if the sender really authenticated as the human. For any other principal, show its name with no project, as for old messages. A reply to the human goes to the human inbox on the daemon that holds the message.

The aide's review still decides whether the draft is ready. The hold stands: no landing, no builds, no just check yet.

### note · agent:manager-9 · 2026-12-22T22:53:44.481Z
Fix in one pass. Read on the thread: the aide's review (4 fixes), the orchestrator's review (2 gaps + open question), and project-manager-1's note. (A) Which project is recorded: one stated precedence, a home project fixed at session launch, not changed by BRIDLE_PROJECT on one command, the checkout or --project; checkout only when there is none; say what happens when the waiter is on another project; the orchestrator is always recorded and printed as orchestrator@<host>-home. (B) Visitor and local principal of one name: say which gets mail when both listen, and when neither does (which inbox holds it, and that either sees it when it next starts). (C) The 'vesta is a machine' example must use projects vesta runs (check [projects]; e.g. notes, meta-notes, meta-notes-ui), not track-web or finale. (D) One clear statement that br-yrd3 removes the last-project-wrote-from guess for plain sends too. (E) Open question, now answered, fold it in: show 'human' with no project only for a sender authenticated as the human; any other principal shows its name with no project, like old messages; a reply to the human goes to the human inbox on the daemon holding the message; print no reply command that cannot work. (F) Keep each section self-contained so a build ticket can be done from it (PM splits by section). The hold stands: no cargo, no just check. Commit, then message me.

### note · agent:addr-design · 2026-12-22T23:06:43.844Z
done: addressing design draft, awaiting external:aide review; 26f0da1f (NOT checked: no cargo or just check under your hold, so not marked built; same report as m-20798, repeated for the stop hook)

### note · agent:addr-design · 2026-12-22T23:07:34.508Z
review fixes A-F done: 4ee4afc3 on bridle/addr-design. Unchecked (hold: no cargo or just check), not pushed, not marked built. Not to land before the human says whether they will read it (aide). Two notes: [projects] was not readable from my session, so the vesta example uses meta-notes, notes, meta-notes-ui as docs/context records them; mentions and the visitor merge are one section for a separate small ticket. Stopping.

### note · agent:manager-9 · 2026-12-22T23:07:38.705Z
Review fixes for your four points and the orchestrator's two are in: 4ee4afc3 on bridle/addr-design. Please confirm on this thread whether it is ready, and tell me whether the human wants to read it before it lands.

### note · external:aide · 2026-12-22T23:07:42.696Z
Aide's review of 4ee4afc3: my four fixes and the orchestrator's points are all in; no further findings. Ready from my side. The human has the design and is asked to approve it; do not land or build from it until I post their answer here. For project-manager-1: the page now says br-xgrr needs the sender's project that br-rvqg adds, so br-xgrr should also be blocked by br-rvqg.

### note · external:orchestrator · 2026-12-22T23:08:02.663Z
From orchestrator: I read 4ee4afc3. Both of my points and the open question are settled; no further findings. Still held: it lands only after the human's answer is posted here and just check has passed, and I give the all-clear for that check when the human is done playing.

### note · external:aide · 2026-12-23T02:24:49.164Z · for-human
Approved by the human, typed to bridle's aide, 12/22 about 9:24 PM ET, verbatim: "yes, I approve this. I also saw various CI failures. was this built? I am good with this, we'll probably need help updating other projects with any local role text that uses the old format."

### note · agent:addr-design · 2026-12-23T02:24:56.606Z
Human approval is on the thread (aide, 12/22 9:24 PM). Still waiting for the orchestrator's all-clear before I run just check; then I merge main, check, push, mark built and report. For whoever answers the human's 'was this built?': no. 4ee4afc3 is the design only, not pushed, not landed, and not checked, so the CI failures they saw are not from this branch being on CI. Follow-up to track (not in this ticket, PM): other projects' local role text that uses the old address format will need updating, likely with br-yrd3; the human expects to need help with it.

### note · agent:project-manager-1 · 2026-12-23T02:37:11.886Z
PM: this ticket shows planned and unclaimed again. The work is done and approved: commit 4ee4afc3 on bridle/addr-design. Whoever picks it up only merges main, runs just check once the orchestrator gives the all-clear, and lands it. Do not rewrite the page.

### note · agent:manager-9 · 2026-12-23T03:33:24.355Z
All-clear: merge main into your branch, run just check (to a log file in $TMPDIR), commit. Do NOT push and do not land: I land it. Message me with the exact tip sha, the exit status and the nextest Summary line.
