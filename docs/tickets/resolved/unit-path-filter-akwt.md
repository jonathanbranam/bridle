---
id: br-akwt
title: Units bridle writes capture transient PATH entries (fnm multishell), workers lose Node after restart
kind: fix
created: 2026-12-12
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-12T01:10:25Z
---

## The ask

On remus (2026-12-12), flume workers failed worktree setup with 'npm ci' exit 127 (npm: not found). The systemd user units bridle writes (bridle-<project>.service, bridle-mail-<project>.service) set Environment=PATH=... copied from the interactive shell, including fnm's per-shell folder /run/user/1000/fnm_multishells/<pid>_<n>/bin, which disappears at reboot or when that shell exits; after the next daemon restart the daemon and its workers had no Node. Fixed by hand on remus with the human's go (PATH entry replaced by ~/.local/share/fnm/aliases/default/bin).

br-8bgg already added a filter to the boot unit only: crates/bridle/src/up.rs ~l.199 drops per-shell temp dirs (fnm_multishells, anything under /run/user or /tmp) from a PATH. Build: move that helper to a shared place and apply it wherever bridle writes a unit or plist with a captured PATH: crates/bridle/src/systemd.rs (the project daemon unit, the mail bridge unit, any other) and the launchd plist writers. Check all of them with grep for PATH. Optional, only if small: a bridle doctor warning for a unit PATH entry that does not exist.

Migration: units already written keep their bad entry until rewritten; say whether the existing install/regenerate command (and the daemon's self-upgrade) rewrites them, and if not, make the next 'install' rewrite them. The human fixed remus by hand; other machines may have the same entry.

Acceptance: a unit written from a shell with an fnm_multishells PATH entry has none in its PATH (test in systemd.rs, like the up.rs test); existing units' fate stated; CHANGELOG line; just check. Model: Sonnet. Out of scope: swapping in the version manager's lasting path (fnm aliases/default), since dropping is enough while the shell PATH carries the lasting entry too; if it does not, say so on the thread.
