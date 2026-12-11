---
id: br-8bgg
title: bridle up starts the orchestrator in the wrong folder (tmux pane has no -c), and bakes a per-shell fnm PATH into the boot unit
kind: bug
created: 2026-12-11
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-mru4]
resolved: 2026-12-11T23:38:52Z
---

## The ask

Seen on remus, 2026-12-11, the first time `bridle up` was installed there (to-do br-mru4). The human, verbatim: "it started in the wrong folder".

Cause: crates/bridle/src/up.rs runs `tmux new-session -d -s bridle` or `tmux new-window -d` with no `-c <dir>`. `orchestrator_command` adds `--project <host>-home`, but `bridle session orchestrator` starts `claude` in the pane's working directory, which is whatever tmux picks: the systemd unit's cwd ($HOME) at boot, or the active pane's folder in an existing server. The first start sat there for 4 minutes, wrote no transcript, and exited 1 (`~/.bridle/orchestrator.exits`: "orchestrator claude ended: exit 1"). Most likely it was stuck at the folder-trust prompt for $HOME. The second start ran in a wrong folder.

Build:
1. Start the pane in the home project's repo: pass `-c <repo of <host>-home>` (from the registry or [projects]) to tmux. Or have `bridle session orchestrator --project X` change to X's repo itself before starting claude, which also fixes a hand-run session from the wrong folder. Prefer the latter if it is simple, and do both if needed.
2. Open the window as a shell and type the command into it (rule tmux-shell-first), so the pane outlives a session exit and a relaunch has a pane to use. Today the window is bound to the command, so the `bridle` session vanished when claude exited, taking the evidence with it.
3. `bridle up --install` on Linux wrote the installing shell's PATH into bridle-up.service, including `/run/user/1000/fnm_multishells/<pid>_<ts>/bin`, a per-shell temp dir that won't exist after a reboot. Drop such entries (fnm_multishells, anything under /run/user or /tmp) from the PATH it writes. Check the launchd plist for the same.

Acceptance: tests that the tmux command carries the home repo as its start directory (or that session changes to the project's repo); the unit's PATH has no per-shell temp dirs; `just check`. Then redo br-mru4's reboot drill on remus.
