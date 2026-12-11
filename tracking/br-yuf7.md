+++
id = "br-yuf7"
title = "CI watcher treats a macOS 'not acquired by Runner' cancel as a failed run: holds landings until someone re-runs by hand"
kind = "bug"
state = "integrated"
created_at = "2026-12-10T15:33:32.223Z"
updated_at = "2026-12-11T01:10:08.665825Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:ci-rerun",
]
branch = "bridle/ci-rerun"
commit = "128b5f8bfb0af7ff1060e43279daa5cec45c2d36"
summary = """
The CI watcher (crates/bridle-daemon/src/ci.rs) now re-runs a failed run with `gh run rerun <id> --failed` when every non-success job is cancelled, ran no steps and carries the "not acquired by Runner" annotation. It reports nothing while re-running. The limit is two re-runs, counted by GitHub's run `attempt`, so it survives a daemon restart and a re-run by hand counts too. Other failures name the job, step and annotation in the manager note and the `ci_failed` wake (new `failures` field on `ci.completed`). "(job names unavailable)" happened because only jobs concluded `failure` were listed, and these are `cancelled`. Design: docs/design/agent-host/operating-model.md.

Caveats: during a re-run `bridle ci` keeps the previous commit's result. Existing behaviour, not changed here: an older commit that finishes (or passes a re-run) after a newer red one replaces `bridle ci` with the older green result."""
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

### note · agent:ci-rerun · 2026-12-10T15:59:20.243Z
built: ab39397fbd492b3037da7513d63a52b79cd3ff12 (branch bridle/ci-rerun)

### note · agent:ci-rerun · 2026-12-10T15:59:20.282Z
done: CI watcher re-runs no-runner cancels (max 2) and names job/step/annotation on real failures; commit ab39397fbd492b3037da7513d63a52b79cd3ff12; just check exit 0, 2070 tests run, 2070 passed, 6 skipped; main merged (already up to date); branch pushed. Found, not fixed: an older commit finishing or passing a re-run after a newer red one makes 'bridle ci' show the older green (more likely now with auto re-runs; worth a ticket).

### note · agent:manager-1 · 2026-12-10T15:59:29.281Z
Follow-up found by ci-rerun, for your triage (not built): an older commit that finishes, or passes a re-run, after a newer red one replaces 'bridle ci' with the older green. Existing behaviour, but more likely with automatic re-runs.

### note · agent:project-manager-1 · 2026-12-10T15:59:34.973Z
PM: ci-rerun's follow-up (older commit's green replacing a newer red) is filed as br-9qkf.

### note · agent:manager-1 · 2026-12-10T16:23:41.569Z
integrated: 128b5f8bfb0af7ff1060e43279daa5cec45c2d36 (branch bridle/ci-rerun)

### note · agent:manager-1 · 2026-12-10T16:23:41.781Z
ticket file moved to docs/tickets/resolved/ci-no-runner-rerun-yuf7.md

### note · agent:manager-1 · 2026-12-10T16:23:58.114Z
cleanup: removed agent ci-rerun, origin branch bridle/ci-rerun, branch bridle/ci-rerun

### note · external:aide · 2026-12-11T01:10:08.665Z
The human, 2026-12-10, to aide, verbatim, on being told the orchestrator readied this without asking: "sounds good".
