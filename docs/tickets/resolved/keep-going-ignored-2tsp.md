---
id: br-2tsp
title: "A scheduled restart ignores the human's keep going: 20 minutes later it restarts the session with no handover"
kind: bug
created: 2026-12-25
created_by: external:orchestrator
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-zpaj]
resolved: 2026-12-25T04:30:58Z
---

## The ask

Since br-zpaj, a session warns the human before a scheduled restart, and if they say "keep going" it does not write the handover note. But `run_restart` (crates/bridle-daemon/src/sessions.rs, about line 480) then waits 20 minutes for the note, takes its absence as a failure and runs `bridle session restart --fresh`: the human loses what they are typing, and the session loses its context too. That is worse than what br-zpaj set out to fix.

The human, 2026-12-24: "I need a warning before that happens so i can copy/paste what i am writing."

Build: let the session decline a scheduled restart. When the human says keep going, the session runs one command (`bridle session keep` if it fits, it already exists for the context limits) and the pending scheduled restart is cancelled: no `--fresh`, no retry until its next scheduled time. Say so in the restart request text and in the aide and advisor role files.

Keep: a session that never answers (stuck or dead) still gets the `--fresh` fallback. The hard context limit still has no override.

Out of scope: detecting a half-typed draft; any UI.

Check: a test beside the existing run_restart ones: declined means no second attempt; silent means `--fresh` as today. CHANGELOG, just check. Model: Sonnet. Goes before br-brjp's successors in the queue.
