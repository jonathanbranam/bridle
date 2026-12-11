---
id: br-y3xg
title: Alert the human when a project's daemon is down or crash-looping (flume failed 8,000+ starts on remus unnoticed)
kind: feature
created: 2026-12-11
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-68u2]
resolved: 2026-12-11T23:52:46Z
---

## The ask

Seen 2026-12-11 on remus: after a reboot, flume's daemon (systemd bridle-flume.service) failed every start for about 12 hours, more than 8,300 restarts (cause: br-68u2). Nobody was told. The daemon that would raise an incident is the one that couldn't start, and the human found it only because tmux was missing.

The human, 2026-12-11, verbatim, on the aide's suggestion of an alert for a daemon service that keeps failing to start: "lol; yeah sounds good".

The ask: when a project's daemon on a machine is not answering, or its service is restart-looping, for more than a few minutes, the human hears about it through the usual channel (an incident on another daemon that is up, ideally the machine's home daemon, so it shows in `bridle status` and reaches the aide and orchestrator). Simplest likely shape: the home daemon (or the gateway, which already knows every project) checks each registered project's daemon on this machine on a timer, and raises an incident naming the project, how long it has been down, and the last lines of its daemon.log. Do not restart anything automatically.

Acceptance: a test with a registered project whose daemon is unreachable raises one incident (not one per check) and clears it when the daemon comes back; docs updated (the incidents doc and the daemon doc); `just check`.

Out of scope: fixing the cause of the crash (br-68u2), and checking daemons on other machines.
