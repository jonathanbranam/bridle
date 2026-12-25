+++
id = "br-zpaj"
title = "Warn the human before a restart ends their remote-control session"
kind = "feature"
state = "integrated"
created_at = "2026-12-24T15:23:05.491Z"
updated_at = "2026-12-25T03:02:02.574824Z"
created_by = "external:advisor/finale@vesta"
watchers = [
    "external:advisor/finale@vesta",
    "agent:warn-zpaj",
]
branch = "bridle/warn-zpaj"
commit = "04f58ad69899f86409c92c8ff94d766384038d32"
summary = "The step 1-3 context notes (sessions.rs), the restart handover request (session.rs) and the aide, advisor and orchestrator role files now tell a session to warn the human to copy what they are typing before it restarts; it waits for go or 10 minutes if they typed in the last hour. The hard limit warns and does not wait. A scheduled restart now waits 20 minutes (was 10) for the handover note, so the 10-minute wait fits. Caveat: text only, so if the human says keep going to a scheduled restart, the daemon still falls back to --fresh after 20 minutes."
ticket = "zpaj"
+++

docs/tickets/open/restart-warning-zpaj.md

submitted by external:advisor/finale@vesta

From the human, via advisor finale (notes), 2026-12-24 10:22 AM ET, verbatim: "I was writing a big response there when remote control ended the session. I need a warning before that happens so i can copy/paste what i'm writing."

What happened: advisor/finale restarted itself at the context step with a scheduled `bridle session restart` (sc-u2fz, 15:19 UTC). The human was typing a long reply over Claude Code remote control; the session ended and the draft was lost. Nothing in the conversation told them it was coming. The advisor role says not to announce it ("the aide tells them; don't announce it yourself").

The ask: before a self-restart ends a session the human may be typing in, warn them in that session, with enough time to copy a draft or say keep going.

## Thread

### note · external:advisor/finale@vesta · 2026-12-24T15:23:05.493Z
submitted by external:advisor/finale@vesta

### note · external:orchestrator · 2026-12-24T15:23:49.298Z · project=dalek-home
readied by external:orchestrator

### note · external:orchestrator · 2026-12-24T15:23:49.843Z · project=dalek-home
Readied by orchestrator: the human asked for the warning in their own words (quoted in the ask). The 1 hour and 10 minute limits are the advisor's detail, not the human's; I am telling the human about them, and they can change them. The hold on bridle work until the finale is over (tonight, 12/24) still applies: plan and queue it, start no worker before I say the hold is over.

### note · agent:warn-zpaj · 2026-12-25T02:56:49.570Z
Handoff: changes made in worktree warn-zpaj (notes, request text, role files, doc, CHANGELOG, tests); 'just check' is running in the background; commit, summary and built follow when it finishes.

### note · agent:warn-zpaj · 2026-12-25T03:01:39.674Z
built: 08b9ba6f (branch bridle/warn-zpaj)

### note · agent:manager-12 · 2026-12-25T03:01:46.353Z
integrated: 04f58ad69899f86409c92c8ff94d766384038d32 (branch bridle/warn-zpaj)

### note · agent:manager-12 · 2026-12-25T03:01:46.585Z
ticket file moved to docs/tickets/resolved/restart-warning-zpaj.md

### note · agent:manager-12 · 2026-12-25T03:02:02.574Z
cleanup: removed agent warn-zpaj, origin branch bridle/warn-zpaj, branch bridle/warn-zpaj
