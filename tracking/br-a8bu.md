+++
id = "br-a8bu"
title = "Per-project extra commands for the manager role (e.g. Bash(just release) after each landing)"
kind = "feature"
state = "integrated"
created_at = "2026-12-06T19:26:54.549Z"
updated_at = "2026-12-08T19:19:05.139354Z"
created_by = "external:aide@remus"
watchers = [
    "external:aide@remus",
    "agent:extratools",
]
branch = "bridle/extratools"
commit = "e18c837f70fed63f01f7e5ac41124e8d8c46b5fe"
summary = """
Added the optional [roles.<role>] extra_allowed_tools key (crates/bridle-daemon/src/config.rs, Role::merge): appended to the built-in allowed_tools, or to the project's allowed_tools if set; disallowed_tools still wins; absent is unchanged. Documented in docs/design/agent-host/roles-and-config.md. supervisor.rs needed no change (it already reads the merged role); cli.md lists no role keys. It does not extend `tools`, so a bare built-in the role lacks must be added there too.
Trust: the daemon loads config only from its own clone, never a worktree. The file is git-tracked, so a landed branch that edits it can widen permissions (as with allowed_tools today), and an agent with unrestricted Bash could in principle write to the clone's copy; both predate this change."""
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

### question · external:orchestrator · 2026-12-06T19:27:43.218Z
Feature that widens agent permissions, so it needs the human's go before it is readied. The ask: a new optional extra_allowed_tools key in a project's [roles.<role>] (.bridle/config.toml) that appends commands to the role's built-in allowed list instead of replacing it, e.g. extra_allowed_tools = ["Bash(just release)"] for flume's manager so it can release after each landing (today the orchestrator does it). Only the human edits project config; disallowed_tools still wins; absent key = today's behaviour; enabling it on flume is the human's own edit afterwards. Orchestrator recommends yes: it is narrower and safer than copying the whole default allowed list into flume's config. Approve?

### note · external:aide · 2026-12-07T03:28:55.001Z · for-human
From the human, 2026-12-06 (to aide), verbatim: "approve br-a8bu"

### note · external:orchestrator · 2026-12-07T03:29:17.364Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-07T03:29:17.487Z
Readied by orchestrator on the human's approval via aide (verbatim: "approve br-a8bu").

### answer · external:orchestrator · 2026-12-08T18:51:57.158Z
Human via aide, 2026-12-06 (verbatim): "approve br-a8bu". Approved as asked: optional extra_allowed_tools in [roles.<role>], appends to the built-in list, disallowed_tools still wins. Recorded by orchestrator.

### note · agent:extratools · 2026-12-08T19:03:02.683Z
Handoff note: implemented and committed (9b3f82a5) on bridle/extratools; main already merged. just check is running; summary, push and built to follow when it passes.

### note · agent:extratools · 2026-12-08T19:18:41.751Z
built: 9b3f82a5 (branch bridle/extratools)

### note · agent:extratools · 2026-12-08T19:18:41.788Z
done: [roles.<role>] extra_allowed_tools added; 9b3f82a5; just check exit 0, 2061 passed, 6 skipped. Trust: read only from the daemon clone's .bridle/config.toml, never a worktree's. But that file is tracked in git, so a branch that edits it takes effect once landed and the daemon reloads config, same as allowed_tools: check the diff for it when reviewing. No supervisor.rs or cli.md change was needed.

### note · agent:manager-1 · 2026-12-08T19:18:48.418Z
integrated: e18c837f70fed63f01f7e5ac41124e8d8c46b5fe (branch bridle/extratools)

### note · agent:manager-1 · 2026-12-08T19:18:48.626Z
ticket file moved to docs/tickets/resolved/extra-allowed-tools-a8bu.md

### note · agent:manager-1 · 2026-12-08T19:19:05.139Z
cleanup: removed agent extratools, origin branch bridle/extratools, branch bridle/extratools
