---
id: br-bad7
title: Mail bridge logs the AWS access key id every 15 minutes (aws_config INFO line)
kind: bug
created: 2026-12-10
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-10T15:04:28Z
---

## The ask

Reported by manager-1 (bridle) 2026-12-10: the mail bridge's logs print an aws_config INFO line containing the AWS access key id (secret redacted) every 15 minutes.

Build: raise the log filter for aws_config (and other aws_* crates) to WARN where the mail bridge sets up tracing (crates/bridle-mail, or the 'bridle mail run' command in crates/bridle), so the key id is no longer written. Keep RUST_LOG able to override it. Bridle's own INFO lines stay.

Acceptance: a test or a stated check that an aws_config INFO event is filtered under the default filter while bridle INFO lines still show; CHANGELOG line; just check. Don't restart or kickstart the live bridges. Model: Haiku. May touch the same files as br-7kbz (the bridges' silence): run one after the other. Out of scope: changing how credentials are loaded, scrubbing old log files.
