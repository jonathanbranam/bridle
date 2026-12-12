+++
id = "br-tksz"
title = "bridle ci shows no result after a daemon restart until the next CI run"
kind = "bug"
state = "claimed"
created_at = "2026-12-12T16:26:53.961Z"
updated_at = "2026-12-12T16:51:56.987541Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-restart",
]
priority = "high"
priority_at = "2026-12-12T16:27:08.499138Z"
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
