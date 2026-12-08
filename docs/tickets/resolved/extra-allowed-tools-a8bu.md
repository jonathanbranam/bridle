---
id: br-a8bu
title: Per-project extra commands for the manager role (e.g. Bash(just release) after each landing)
kind: feature
created: 2026-12-06
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-08T19:18:48Z
---

## The ask

A project can add a few allowed commands to a role without re-listing the role's whole allowed_tools. Today a project's [roles.X] allowed_tools REPLACES the built-in list (docs/design/agent-host/roles-and-config.md ~l.49-110), so granting the manager Bash(just release) means copying every default and tracking future changes. Flume (release step after each landing, see br-39e9) needs the manager to run Bash(just release); until this ships the orchestrator runs it.

Build: a new additive key in a project's [roles.<role>] in .bridle/config.toml, extra_allowed_tools = ["Bash(just release)"], appended to the role's built-in allowed_tools (same shape as the additive disallowed_tools). Only the human edits project config; agents still may not widen permissions. Files: crates/bridle-daemon/src/config.rs (role parsing/merge), supervisor.rs where allowed_tools is resolved, docs/design/agent-host/roles-and-config.md, docs/design/cli.md if config is listed. Unknown-key warnings must not fire for it. If both allowed_tools and extra_allowed_tools are set, the extras are appended to the replaced list. A deny in disallowed_tools still wins.

Migration: none; the key is optional and absent means today's behaviour.

Acceptance: tests (extra appended to default; combined with allowed_tools; disallowed still wins; absent unchanged); roles-and-config.md updated; CHANGELOG line; just check. Model: Sonnet. Out of scope: per-agent or per-ticket grants, a doctor check, enabling it on flume (the human edits flume's config).
