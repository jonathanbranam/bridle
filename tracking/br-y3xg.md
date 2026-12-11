+++
id = "br-y3xg"
title = "Alert the human when a project's daemon is down or crash-looping (flume failed 8,000+ starts on remus unnoticed)"
kind = "feature"
state = "claimed"
created_at = "2026-12-11T21:44:13.542Z"
updated_at = "2026-12-11T21:55:46.475894Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:down-alert",
]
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
