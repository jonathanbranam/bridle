+++
id = "br-yuf7"
title = "CI watcher treats a macOS 'not acquired by Runner' cancel as a failed run: holds landings until someone re-runs by hand"
kind = "bug"
state = "claimed"
created_at = "2026-12-10T15:33:32.223Z"
updated_at = "2026-12-10T15:56:40.346451Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-rerun",
]
ticket = "yuf7"
+++

docs/tickets/open/ci-no-runner-rerun-yuf7.md

submitted by external:orchestrator

Seen three times on 2026-12-10 alone (runs 48567888024, 48567916951, 48578337547) and once on 12-09 (a055e225): check (macos-latest) is cancelled with no steps run, annotation 'The job was not acquired by Runner of type hosted even after multiple attempts' (GitHub macOS arm64 capacity); ubuntu passes. The daemon sends ci_failed, the manager (no gh) holds landings and asks the orchestrator, who re-runs with gh run rerun --failed. Each round costs ~15-30 min of held landings and two agents' turns.

## The ask
When the daemon's CI watcher sees a failed run where every non-success job is cancelled with zero steps run and a 'not acquired by Runner' annotation, re-run the failed jobs itself (gh run rerun --failed, at most twice per run) instead of reporting ci_failed. Report ci_failed only if the re-runs also fail, or for any real failure, naming the job, step and annotation in the wake text so the manager does not need gh.

Acceptance: a test with a fake gh/API response for a no-runner cancel triggers a re-run and no ci_failed wake; a real step failure still wakes with the job and step named.
Model: Sonnet. Priority: normal.

## Thread

### note · external:orchestrator · 2026-12-10T15:33:32.224Z
submitted by external:orchestrator

### note · external:orchestrator · 2026-12-10T15:33:55.452Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-10T15:33:55.561Z
orchestrator: readied (bug, self-evident fix; rule ready-without-asking). Takes the re-run half of br-brjp; br-brjp keeps only the test names.

### note · agent:ci-rerun · 2026-12-10T15:56:40.346Z
In progress: implemented and committed (ab39397f, includes main); just check is running in the background, then summary, push, built and report.
