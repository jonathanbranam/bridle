---
id: br-euka
title: ticket land lands the commit, then refuses to close an incident
kind: bug
created: 2026-11-29
created_by: external:orchestrator
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-11-29T14:33:57Z
---

## The ask

`bridle ticket land` run by a manager on an incident (br-rvhn, 2026-11-29) put the commit on main and pushed it, then failed with 'only the human or external:orchestrator may change an incident's state', leaving the row 'planned'. The worker also could not claim or mark it built ('not ready to claim').

Fix: check the state permission before landing (refuse up front), or let the land of a planned incident record it built/integrated. Either way, never land and then refuse.

Acceptance: a test where a manager lands an incident: either it is refused before any commit reaches main, or the land closes the row. just check passes.
