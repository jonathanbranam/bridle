+++
id = "br-brjp"
title = "bridle ci shows which job and test failed, and re-runs a job GitHub cancelled before any step ran"
kind = "feature"
state = "claimed"
created_at = "2026-11-17T22:01:49.708Z"
updated_at = "2026-12-25T03:02:13.131202Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-brjp",
]
priority = "low"
priority_at = "2026-12-23T20:00:25.469500Z"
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
