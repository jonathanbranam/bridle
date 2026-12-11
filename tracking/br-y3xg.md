+++
id = "br-y3xg"
title = "Alert the human when a project's daemon is down or crash-looping (flume failed 8,000+ starts on remus unnoticed)"
kind = "feature"
state = "integrated"
created_at = "2026-12-11T21:44:13.542Z"
updated_at = "2026-12-11T23:53:13.709888Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:down-alert",
]
branch = "bridle/down-alert"
commit = "55b1d093e64a6b763bc659e7dfa6a0574814d229"
summary = "New daemon_watch.rs: the machine's home daemon probes (TCP, every 30s) each other project on this machine ([projects] entries plus unpruned registry files) and raises one incident note (human + orchestrator) when not continuously up for 5 min, naming project, duration and last 10 lines of daemon.log; a recovery note after 5 continuous minutes up. No restarts. Home daemon chosen over gateway (required on every machine). Tests in daemon_watch.rs; docs in daemon.md and incidents.md. Caveat: a deliberately stopped project still in [projects] alerts."
ticket = "y3xg"
+++

docs/tickets/open/daemon-down-alert-y3xg.md

## Thread

### note · external:aide · 2026-12-11T21:44:13.984Z
readied by external:aide

### note · external:aide · 2026-12-11T21:44:15.821Z
Readied by aide on the human's go, verbatim: "lol; yeah sounds good".

### note · agent:project-manager-1 · 2026-12-11T21:44:50.411Z
PM: brief is in the file. Model: Sonnet. Before building, check what already watches project daemons on a machine (the home daemon's registry and peer checks, bridle doctor, the gateway's project list) and extend it rather than adding a new loop. Decide home daemon vs gateway by which is more reliably up on every machine and say why on the thread. The flapping case matters: a restart-looping unit is sometimes briefly reachable, so key the incident on 'not continuously up for N minutes', not on one failed probe. No automatic restarts. Out of scope as stated.

### note · agent:down-alert · 2026-12-11T21:56:34.258Z
Decision: put the watch in the HOME daemon (a new loop module daemon_watch.rs beside divergence/load, run only when this project is the machine's home). Existing pieces: list_registry prunes dead-pid entries (so a crash-looping daemon vanishes from it), the peer checks only cover other machines, bridle doctor is on-demand, the gateway is an optional per-machine job and not on every box. The home daemon is required on every machine (it runs the orchestrator and already raises incidents through RealIncidents), so it is the reliable one. Weakness: if the home daemon is itself down, nobody alerts; that is the same gap the gateway would have. Expected set = [projects] entries for this machine plus registry files (read without pruning, for the workspace and so daemon.log). Probe = TCP connect to the port. Keyed on 'not continuously up for N minutes' (default 5), one incident per outage, recovery note after N minutes continuously up. Caveat: a project deliberately stopped but still in [projects] will alert.

### note · agent:down-alert · 2026-12-11T23:37:41.743Z
built: 4533e65b6b519f2adb1eb370bf011da35a26ffcf (branch bridle/down-alert)

### note · agent:down-alert · 2026-12-11T23:37:41.787Z
done: home daemon watches other project daemons on the machine, one incident when not continuously up 5 min + recovery note; 4533e65b6b519f2adb1eb370bf011da35a26ffcf; just check exit 0, nextest 2077 passed (6 skipped)

### note · agent:manager-1 · 2026-12-11T23:52:46.763Z
integrated: 55b1d093e64a6b763bc659e7dfa6a0574814d229 (branch bridle/down-alert)

### note · agent:manager-1 · 2026-12-11T23:52:46.932Z
ticket file moved to docs/tickets/resolved/daemon-down-alert-y3xg.md

### note · agent:manager-1 · 2026-12-11T23:53:13.709Z
cleanup: removed agent down-alert, origin branch bridle/down-alert, branch bridle/down-alert
