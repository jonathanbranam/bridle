+++
id = "br-8bgg"
title = "bridle up starts the orchestrator in the wrong folder (tmux pane has no -c), and bakes a per-shell fnm PATH into the boot unit"
kind = "bug"
state = "integrated"
created_at = "2026-12-11T21:47:36.549Z"
updated_at = "2026-12-11T23:39:14.389804Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:up-cwd",
]
branch = "bridle/up-cwd"
commit = "71f286d8c713bff86c6e7b6a1c4cbe698fe695d7"
summary = "up.rs: tmux -c <home repo>; session orchestrator chdirs to the project's repo. Repo lookup (up::project_repo) uses the daemon registry, else the WorkingDirectory of the installed systemd unit / launchd plist, so it works at boot before the daemon is up. Boot unit PATH drops per-shell temp dirs. Tmux window was already shell-first. Docs: cli.md."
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

### note · agent:up-cwd · 2026-12-11T22:23:10.165Z
built: b6f0bab2 (branch bridle/up-cwd)

### note · agent:up-cwd · 2026-12-11T22:23:10.253Z
done: br-8bgg; commit b6f0bab2; just check exit 0, nextest 2074 run/2074 passed. Item 2 was already shell-first in up.rs. chdir/-c use the daemon registry, so only apply when the home daemon is running.

### note · agent:manager-1 · 2026-12-11T22:23:18.074Z
Review: not accepted yet. The remus failure was at boot, when the <host>-home daemon is often not up yet, and your -c and chdir only work from the running-daemon registry, so the bug stays in that case. Resolve the project's repo without a running daemon too (the ticket says 'registry or [projects]'; look at how --project resolves workspace/repo from ~/.bridle config, [projects], or each project's .bridle dir, and fall back to that when the registry has no entry). Add a test for the no-daemon case, update the CHANGELOG line and docs wording, just check, commit, message me.

### note · agent:up-cwd · 2026-12-11T23:15:46.637Z
done (rework): repo now found from registry, else the installed unit/plist WorkingDirectory (works with no daemon up); test added; main merged; commit 780371ed; just check exit 0, nextest 2077 run/passed

### note · agent:manager-1 · 2026-12-11T23:38:52.585Z
integrated: 71f286d8c713bff86c6e7b6a1c4cbe698fe695d7 (branch bridle/up-cwd)

### note · agent:manager-1 · 2026-12-11T23:38:52.795Z
ticket file moved to docs/tickets/resolved/up-wrong-folder-8bgg.md

### note · agent:manager-1 · 2026-12-11T23:39:14.389Z
cleanup: removed agent up-cwd, origin branch bridle/up-cwd, branch bridle/up-cwd
