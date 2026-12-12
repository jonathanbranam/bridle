---
id: br-3qrh
title: "UI tickets: screenshots at phone and desktop widths, looked at by worker and manager"
kind: fix
created: 2026-12-12
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-z8ru]
resolved: 2026-12-12T16:26:59Z
---

## The ask

The human, 2026-12-12 (to aide), verbatim: 'UI work should be checking phone and desktop screenshot sizes. I don't know. The question there is yes. As long as it's installed, they should always be checked. If it's not installed, ask me to install it.' This answers br-z8ru's question: option A is approved, in every project. Why: a meta-notes-ui checkbox shipped with its X drawn outside the box and nobody had looked at it.

Build: edit workflow/base/rules/verify-ui-in-a-browser.md (and the lines in workflow/base/roles/worker.md and manager.md that restate it, if needed). For any change a user sees: (1) the worker takes screenshots with playwright-cli at about 390px and 1280px wide, showing each changed control in each of its states, looks at them, says what looks right or wrong (not only that it works), and attaches or names them on the ticket thread; (2) the manager opens and looks at the screenshots before merging, and sends back a done message without them; (3) prefer native elements or the project's framework component over a hand-built one (e.g. a real checkbox, not a letter X); a hand-rolled control needs a one-line reason; (4) if the browser tool is missing, ask the human to install it, never skip. Check that bridle can attach an image to a thread; if it cannot, keep the files somewhere that survives the worktree's cleanup and name the paths, and say which on the thread. Keep the rule short.

Acceptance: rule text carries the four points with the human's quote as the why; CHANGELOG line; just check. Model: Haiku. Out of scope: a bridle gate requiring an image (option B), a reviewer agent or UI guideline file (option C).
