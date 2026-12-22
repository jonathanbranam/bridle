+++
id = "br-rvqg"
title = "Delivered messages name the sender with its project and a reply command that works"
kind = "fix"
state = "planned"
created_at = "2026-12-22T22:34:44.035Z"
updated_at = "2026-12-22T22:50:35.176426Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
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
