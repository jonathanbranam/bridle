+++
id = "br-v6zn"
title = "Write the agent addressing design: one page for sending, receiving and replying"
kind = "docs"
state = "planned"
created_at = "2026-12-22T22:36:31.809Z"
updated_at = "2026-12-22T22:50:07.806311Z"
created_by = "agent:project-manager-1"
watchers = ["agent:project-manager-1"]
priority = "high"
priority_at = "2026-12-22T22:36:32.967356Z"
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
