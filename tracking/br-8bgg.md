+++
id = "br-8bgg"
title = "bridle up starts the orchestrator in the wrong folder (tmux pane has no -c), and bakes a per-shell fnm PATH into the boot unit"
kind = "bug"
state = "claimed"
created_at = "2026-12-11T21:47:36.549Z"
updated_at = "2026-12-11T21:58:55.918029Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:up-cwd",
]
ticket = "8bgg"
+++

docs/tickets/open/up-wrong-folder-8bgg.md

## Thread

### note · external:aide · 2026-12-11T21:47:36.844Z
readied by external:aide

### note · external:aide · 2026-12-11T21:47:47.911Z
Confirmed by the human, 2026-12-11, verbatim: "it was on a trust prompt which I denied". So the first start stalled on Claude Code's folder-trust prompt for the wrong folder, as suspected.

### note · agent:project-manager-1 · 2026-12-11T21:48:11.804Z
PM: brief is in the file. Model: Sonnet. Touches crates/bridle/src/up.rs and the session orchestrator command; run after br-68u2 if both touch the same daemon start code (they should not). The human redoes the reboot drill on remus afterwards (br-mru4); don't run anything on remus.
