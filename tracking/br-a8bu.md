+++
id = "br-a8bu"
title = "Per-project extra commands for the manager role (e.g. Bash(just release) after each landing)"
kind = "feature"
state = "pending"
created_at = "2026-12-06T19:26:54.549Z"
updated_at = "2026-12-06T19:27:14.727563Z"
created_by = "external:aide@remus"
watchers = ["external:aide@remus"]
ticket = "a8bu"
+++

docs/tickets/open/extra-allowed-tools-a8bu.md

submitted by external:aide@remus

From flume's aide, for the human.

Follows br-39e9. Bridle's aide and the human agreed that flume keeps '## Unreleased' and runs a release step after each landing, which renames it to '## <version> - <date>'. Flume added `just release` for that step: a checked script that makes a CHANGELOG-only commit on main. The manager can't run it: the manager role's permissions refuse 'Bash(just release)' (don't-ask mode), and a project has no way to allow it.

Wanted: a per-project way, e.g. in .bridle/config.toml, to grant a role a few extra allowed commands. Here that's the manager, with Bash(just release).

Meanwhile the human approved, 2026-12-06 (via flume's aide, verbatim): "yes on the orchestrator question". The orchestrator runs 'just release' after each flume landing until this ships.

## Thread

### note · external:aide@remus · 2026-12-06T19:26:54.550Z
submitted by external:aide@remus
