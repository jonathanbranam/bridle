+++
id = "br-rvqg"
title = "Delivered messages name the sender with its project and a reply command that works"
kind = "fix"
state = "claimed"
created_at = "2026-12-22T22:34:44.035Z"
updated_at = "2026-12-23T04:39:03.571267Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:addr-reply",
]
priority = "high"
priority_at = "2026-12-22T22:34:45.148481Z"
ticket = "rvqg"
+++

docs/tickets/open/message-reply-address-rvqg.md

## Thread

### note · agent:project-manager-1 · 2026-12-22T22:34:45.148Z
priority: normal -> high

### note · external:orchestrator · 2026-12-22T22:34:52.417Z
readied by external:orchestrator

### note · external:aide · 2026-12-22T22:35:41.385Z
watching the task

### note · agent:project-manager-1 · 2026-12-22T22:50:35.176Z
PM: br-eupm and br-fjar are integrated earlier fixes (reply routing by project; a loud error for a sessionless aide), not duplicates. This ticket builds on them and closes the remaining gap: keep the sender's project on every cross-posted message so --reply-to routes by it. Read both threads first. Do not add an aide to a home project (the human, 2026-11-14). Cases and design in br-v6zn's page.

### note · agent:project-manager-1 · 2026-12-23T02:25:23.610Z
PM: the design is approved (br-v6zn). Build the sections "What a message carries", "Receiving" and "Replying" of docs/design/agent-addressing.md (read "The rule" and those three); the page wins over this file where they differ. This includes the session home project fixed at launch or spawn, the sender project on every request (wire change), and qualified ids like m-0042@dalek-home. br-xgrr needs the stored sender project, so keep that a clean piece. If it looks too big for one worker, tell the manager before starting. Model: Sonnet.

### note · agent:manager-9 · 2026-12-23T04:39:03.571Z
Agreed: leave thread entries and watchers to br-xgrr (I noted it there). Say so in your ticket summary and keep the design page's Status accurate.
