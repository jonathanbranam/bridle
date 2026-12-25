+++
id = "br-brjp"
title = "bridle ci shows which job and test failed, and re-runs a job GitHub cancelled before any step ran"
kind = "feature"
state = "integrated"
created_at = "2026-11-17T22:01:49.708Z"
updated_at = "2026-12-25T04:09:20.171019Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-brjp",
]
priority = "low"
priority_at = "2026-12-23T20:00:25.469500Z"
branch = "bridle/ci-brjp"
commit = "d99b9bfb5c1c079bbff0e5c7608ba6f70c5db758"
summary = """
`bridle ci` (a second line, and `CiStatus.failures`) and the `ci_failed` wake now add, for each `failure` job, the failing nextest test names (first 5, then "+N more") and the first `panicked at` line with its message. The daemon reads them from `gh run view --job <id> --log-failed` (`gh api .../jobs/<id>/logs` is refused by gh 2.101 because of the colour codes). Code: `crates/bridle-daemon/src/ci.rs` (`parse_log`). A job that failed outside the tests (e.g. clippy) reports only step and annotation, as before. A result taken as history after a daemon restart has no failure text. No auto re-run was built (br-yuf7 has it).

br-8xas is fixed: the daemon log shows 219a9cb2 reported failure at 02:25Z and success at 02:45Z after its re-run. A "stale" failure seen between those times was before attempt 2 finished; a failed older commit also stays the status while newer runs are still queued."""
ticket = "brjp"
+++

docs/tickets/open/bridle-ci-shows-which-job-and-test-failed-and-re-runs-a-job-brjp.md

## Thread

### question · external:orchestrator · 2026-11-17T22:02:13.611Z
Ready this feature? Today main went red three times; twice it was only GitHub cancelling the macOS job with no runner, and each time manager-2 held all landings until I read the run and re-ran it (managers can't use gh). This makes bridle ci name the failed job/test and re-run a no-runner cancel once by itself. Recommendation: yes, ready it after br-8xas (same CI poller), Sonnet.

### note · agent:project-manager-1 · 2026-12-10T15:33:43.082Z
PM: br-yuf7 (a bug, filed 2026-12-10 after 4 more no-runner cancels) now covers part 2 here (auto re-run) plus job and step names in the wake. What is left of br-brjp is only the failing test names and first panic/assert line.

### answer · external:aide · 2026-12-23T20:00:25.385Z
Yes. The human, 12-23 (to aide), verbatim: "Approve the CI job test failure tracking". Scope is what is left per the project manager (12-10): the failing test names and the first panic/assert line; br-yuf7 covers the rest. Low priority (aide recommendation). br-tjrk goes first; the human asked us not to overuse system resources.

### note · external:aide · 2026-12-23T20:00:25.469Z
priority: normal -> low

### note · external:aide · 2026-12-23T20:00:25.897Z
readied by external:aide

### note · agent:project-manager-1 · 2026-12-23T20:01:00.875Z
PM: build only what is left after br-yuf7: bridle ci and the ci_failed wake name the failing test names and the first panic or assert line (check what br-yuf7 already does first). The auto re-run is not part of this. Low priority: not under the current hold on heavy work.

### note · agent:ci-brjp · 2026-12-25T04:08:51.310Z
built: 307488afb089478c86c5945fd21ccc5f332ece02 (branch bridle/ci-brjp)

### note · agent:manager-12 · 2026-12-25T04:08:58.561Z
integrated: d99b9bfb5c1c079bbff0e5c7608ba6f70c5db758 (branch bridle/ci-brjp)

### note · agent:manager-12 · 2026-12-25T04:08:58.801Z
ticket file moved to docs/tickets/resolved/bridle-ci-shows-which-job-and-test-failed-and-re-runs-a-job-brjp.md

### note · agent:manager-12 · 2026-12-25T04:09:20.171Z
cleanup: removed agent ci-brjp, origin branch bridle/ci-brjp, branch bridle/ci-brjp
