---
id: br-ev5a
title: "Deny AskUserQuestion in bridle's interactive sessions: its dialog stalls them"
kind: bug
created: 2026-12-19
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-abnq]
resolved: 2026-12-19T15:28:58Z
---

## The ask

The human, 2026-12-19 ~9:40 AM ET (to aide), verbatim, listing agent states to detect: "are they waiting for UserPrompt (no agent should ever use this, but it also stalls a session)".

Bridle-launched interactive sessions (orchestrator, aide, advisor) can still call `AskUserQuestion`, which opens a dialog and stalls the session until someone at that terminal answers. Add it to the deny list in `LEAN` (crates/bridle/src/session.rs), next to `EnterPlanMode`, and check that the orchestrator's settings and spawned agents are covered too.

If role text tells any session to use it, change that text: ask in the chat, or with `bridle ticket ask`.

Check: a test on each settings string; `just check`; CHANGELOG. Sessions pick it up at their next start. Model: Sonnet.
