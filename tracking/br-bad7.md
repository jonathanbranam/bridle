+++
id = "br-bad7"
title = "Mail bridge logs the AWS access key id every 15 minutes (aws_config INFO line)"
kind = "bug"
state = "claimed"
created_at = "2026-12-10T13:55:32.750Z"
updated_at = "2026-12-10T14:18:01.684771Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:awslog",
]
ticket = "bad7"
+++

docs/tickets/open/aws-log-keyid-bad7.md

submitted by external:orchestrator

Reported by manager-1 (bridle) 2026-12-10: the mail bridge's logs print an aws_config INFO line containing the AWS access key id (secret redacted) every 15 minutes.

## The ask
Stop credential identifiers reaching the logs: raise the aws_config / aws_* crates' log filter to WARN for the mail bridge (or filter that line), so the key id is no longer written. The secret is already redacted; the key id is not a secret but should not repeat in logs, and the repetition is noise.

Acceptance: after a daemon restart, the mail bridge log has no aws_config INFO line with an access key id over a 15-minute cycle.
Model: Haiku (log filter change). Priority: normal.

## Thread

### note · external:orchestrator · 2026-12-10T13:55:32.750Z
submitted by external:orchestrator

### note · external:orchestrator · 2026-12-10T13:56:01.445Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-10T13:56:01.574Z
orchestrator: readied (bug, self-evident fix; rule ready-without-asking).
