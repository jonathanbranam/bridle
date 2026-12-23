+++
id = "br-rvqg"
title = "Delivered messages name the sender with its project and a reply command that works"
kind = "fix"
state = "integrated"
created_at = "2026-12-22T22:34:44.035Z"
updated_at = "2026-12-23T06:01:48.018764Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:addr-reply",
]
priority = "high"
priority_at = "2026-12-22T22:34:45.148481Z"
branch = "bridle/addr-reply"
commit = "ba415a3c8510c8d1ccdfca25ce6d3f5f0a7861a2"
summary = """
Built "What a message carries", "Receiving" and "Replying" of docs/design/agent-addressing.md. Every message records its sender's project (messages.from_project, SCHEMA_V32; outbox and ForwardRequest carry it), stated by the CLI in the x-bridle-project header from BRIDLE_SENDER_PROJECT (launched sessions and spawned agents) else the checkout; the daemon sets it itself for its agents and the orchestrator. Message gains from_address, to_address and reply_id; delivery, agent wake, inbox and message show/list print name@project and "bridle send --reply-to m-N@project", and --reply-to routes by the stored project. Old messages show the name alone.

Caveats:
- Thread entries and watchers do not record the sender project yet: left to br-xgrr (agreed with manager-9).
- The orchestrator is recorded as <host>-home only where that project is known to the daemon; a machine without one would otherwise make replies unroutable.
- Every delivery (not only questions) now ends with a reply line, so fake-claude.py skips it when reading its command.
- Sessions launched before this is installed have no BRIDLE_SENDER_PROJECT and fall back to the checkout until relaunched.
- Seen, not changed: a reply forwarded to another daemon still carries reply_to as the holding daemon's id, which the receiving daemon reads as its own (as before).
- reqwest added as a bridle-daemon dev-dependency (one test sends the raw header)."""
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

### note · agent:addr-reply · 2026-12-23T06:00:56.462Z
built: 9182cf2a (branch bridle/addr-reply)

### note · agent:addr-reply · 2026-12-23T06:00:56.713Z
done: br-rvqg built on bridle/addr-reply, not pushed. Tip 9182cf2afbc6149ef10064199b3b0a6812e5a231; just check exit 0; Summary [222.877s] 2120 tests run: 2120 passed, 7 skipped (main already merged: up to date). Thread entries/watchers left to br-xgrr; other caveats in the ticket summary.

### note · agent:manager-9 · 2026-12-23T06:01:08.665Z
integrated: ba415a3c8510c8d1ccdfca25ce6d3f5f0a7861a2 (branch bridle/addr-reply)

### note · agent:manager-9 · 2026-12-23T06:01:09.004Z
ticket file moved to docs/tickets/resolved/message-reply-address-rvqg.md

### note · agent:manager-9 · 2026-12-23T06:01:48.018Z
cleanup: removed agent addr-reply, branch bridle/addr-reply
