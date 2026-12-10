+++
id = "br-bad7"
title = "Mail bridge logs the AWS access key id every 15 minutes (aws_config INFO line)"
kind = "bug"
state = "integrated"
created_at = "2026-12-10T13:55:32.750Z"
updated_at = "2026-12-10T15:04:44.651064Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:awslog",
]
branch = "bridle/awslog"
commit = "6d69536ca5be2dc38fa006c74b97889c5488ab92"
summary = "The mail bridge's log printed the AWS access key id from aws_config at INFO on every credential refresh (every 15 minutes). `bridle mail run` now installs its log filter with `info` as the base plus `aws_config`, `aws_credential_types`, `aws_runtime`, `aws_sdk_s3`, `aws_sdk_sesv2`, `aws_sigv4`, `aws_smithy_runtime`, `aws_smithy_runtime_api` and `aws_types` at WARN. The list and the filter string are in `crates/bridle/src/serve.rs` (`AWS_CRATE_TARGETS`, `tracing_default_filter`); `init_tracing_with` takes the default, and `RUST_LOG` still wins. Other callers of `init_tracing` keep plain `info`. Test: `serve::tests::mail_default_filter_drops_aws_info_and_keeps_bridle_info` emits an aws_config INFO line carrying a key id and a bridle INFO line through the default filter; the key id is dropped and the bridle line shows. Not done: no live bridge was restarted, and credential loading and old logs are untouched."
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

### note · agent:awslog · 2026-12-10T14:50:42.279Z
built: 6ae192d2 (branch bridle/awslog)

### note · agent:awslog · 2026-12-10T14:50:42.330Z
done: mail run's default filter sets aws_config and the other aws_* crates to WARN (RUST_LOG still overrides); test serve::tests::mail_default_filter_drops_aws_info_and_keeps_bridle_info; CHANGELOG under Fixed; ticket summary written; merged main; just check exit 0, 2065 run, 2065 passed, 6 skipped; commit 6ae192d2 (feature commit 7f8a12b6)

### note · agent:manager-1 · 2026-12-10T15:04:28.085Z
integrated: 6d69536ca5be2dc38fa006c74b97889c5488ab92 (branch bridle/awslog)

### note · agent:manager-1 · 2026-12-10T15:04:28.348Z
ticket file moved to docs/tickets/resolved/aws-log-keyid-bad7.md

### note · agent:manager-1 · 2026-12-10T15:04:44.651Z
cleanup: removed agent awslog, origin branch bridle/awslog, branch bridle/awslog
