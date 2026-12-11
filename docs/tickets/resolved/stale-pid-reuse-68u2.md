---
id: br-68u2
title: Daemon refuses to start after a reboot when its old daemon.json pid now belongs to another process (flume down 12h on remus)
kind: bug
created: 2026-12-11
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-11T22:12:06Z
---

## The ask

Seen on remus, 2026-12-11. remus (WSL2) restarted at 04:29-04:30 ET. Since then flume's daemon (systemd user unit bridle-flume.service) has exited at once on every start, over 8,270 restarts in 12 hours, with:

    error: a daemon for project 'flume' is already running for this workspace /home/jbranam/work/flume-work (pid 415)

`~/work/flume-work/.bridle/daemon.json` is left from the previous boot (pid 415, started_at 2026-12-10T07:32:33Z). After the reboot, pid 415 went to a different process: the remus-home mail bridge (`/proc/415/cgroup` = bridle-mail-remus-home.service). `refuse_if_already_running` (crates/bridle-daemon/src/lib.rs, `pid_alive`) only checks that the pid exists (kill 0), so a reused pid blocks the daemon forever. Every flume agent, the land queue and flume mail have been down since 04:30 ET. Nothing raised an incident, because the daemon that would raise it is the one that can't start.

The human asked bridle's aide to investigate remus after a reboot (2026-12-11, verbatim): "can you help me investigate remus' situation? looks like it rebooted or something and I just ssh in but tmux isn't running; I thought that had been addressed".

The ask: make the already-running check robust to pid reuse. Options: also compare the process's start time to daemon.json's started_at (or to the boot time: a pid from before the last boot is dead); or check that the process really is a `bridle ... serve` for this project/workspace (cmdline); or hold an OS lock (flock on a file in .bridle/) instead of trusting a pid. Pick the simplest that works on macOS and Linux. Check the gateway, mail bridge and any other pid-file checks for the same flaw.

Acceptance: a test where daemon.json names a live pid that isn't this daemon (e.g. the test's own child process) and the daemon starts; the true already-running case still refuses; `just check`.
