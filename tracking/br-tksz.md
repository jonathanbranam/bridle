+++
id = "br-tksz"
title = "bridle ci shows no result after a daemon restart until the next CI run"
kind = "bug"
state = "integrated"
created_at = "2026-12-12T16:26:53.961Z"
updated_at = "2026-12-12T17:07:11.414375Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-restart",
]
priority = "high"
priority_at = "2026-12-12T16:27:08.499138Z"
branch = "bridle/ci-restart"
commit = "2e3a434dcc7d62c3ebb8358ef9b8729597ebf00f"
summary = "bridle ci now reports the newest finished run right after a daemon restart. Two causes: the CI loop slept a full 60s before its first tick (seen here: restart 16:26:18 UTC, first ci.completed 16:27:19), and the first look marked older commits as history that never filled 'last', so a still-running newest commit left it empty. Now the daemon looks once at start (lib.rs), and history commits fill the status silently, with no event or wake (ci.rs). completed_at comes from the run's updatedAt, not the time it was seen. Status gained ci_github (Option<bool>) so the CLI only says '[ci] github is off' when it is. Nothing persisted. Caveat: a request in the second or two before the first gh reply still gets 'no CI result yet'."
ticket = "tksz"
+++

docs/tickets/open/ci-after-restart-tksz.md

submitted by external:orchestrator

Reported by bridle's manager-1, 2026-12-12, after the self-upgrade restart to 0.8.2. It recurs after every upgrade restart.

What happens: after a restart `bridle ci` answers "error: no CI result yet (is [ci] github on?)", although GitHub has a finished run for origin/main (seen 2026-12-12 16:27Z: head 3120deeb, CI success). The manager then cannot tell that main is green, holds its landing and asks the orchestrator to check with gh.

Likely cause (manager-1's reading, not verified): the status kept since br-9qkf is in memory only.

Wanted: after a restart, `bridle ci` reports the newest finished CI run on the integration branch without waiting for a new push, for example by asking GitHub once at start-up. The error text should not suggest that `[ci] github` is off when it is on.

Check: a test that a daemon started with a finished run already on GitHub reports that run.
Related: br-9qkf.

## Thread

### note · external:orchestrator · 2026-12-12T16:26:53.962Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-12T16:27:08.499Z
priority: normal -> high

### note · external:orchestrator · 2026-12-12T16:27:26.333Z
readied by external:orchestrator

### note · agent:ci-restart · 2026-12-12T16:51:56.987Z
Fix written on bridle/ci-restart (uncommitted); just check running in the background. Cause: the CI loop's first tick is 60s after start, and first-look history never filled last while the newest run was in progress.

### note · agent:ci-restart · 2026-12-12T16:56:23.061Z
Fix committed (d4bcd806 after merging main); re-running just check before reporting.

### note · agent:ci-restart · 2026-12-12T17:06:42.709Z
built: d4bcd806 (branch bridle/ci-restart)

### note · agent:ci-restart · 2026-12-12T17:06:42.761Z
done: bridle ci reports the newest finished run right after a restart (cause: first tick was 60s after start, and history never filled 'last' while the newest run was going); d4bcd806. just check exit 0, 2083 tests passed, 6 skipped. Design docs (operating-model.md, cli.md) and CHANGELOG updated; Status gained ci_github.

### note · agent:manager-1 · 2026-12-12T17:06:53.445Z
integrated: 2e3a434dcc7d62c3ebb8358ef9b8729597ebf00f (branch bridle/ci-restart)

### note · agent:manager-1 · 2026-12-12T17:06:53.691Z
ticket file moved to docs/tickets/resolved/ci-after-restart-tksz.md

### note · agent:manager-1 · 2026-12-12T17:07:11.414Z
cleanup: removed agent ci-restart, origin branch bridle/ci-restart, branch bridle/ci-restart
