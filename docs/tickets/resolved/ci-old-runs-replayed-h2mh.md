---
id: br-h2mh
title: "CI watcher announces weeks-old runs as new: false 'CI failed' alerts while main is green"
kind: bug
created: 2026-12-30
created_by: external:orchestrator
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-8xas]
resolved: 2026-12-30T15:27:30Z
---

## The ask

The CI watcher never reports a run that is older than the ones it already knew at its first look. Today it sometimes announces weeks-old runs as new, and an old failure wakes the orchestrator and tells the human "CI failed ... Don't merge until it's green" while main is green.

## What happened (bridle, dalek)

`bridle events --kind ci.completed` shows three replays, each a burst of old commits within seconds:

- 2026-12-24 06:37:31 UTC: 19 old runs, c1344d74 to dc50fe25, all success, so no wake.
- 2026-12-25 09:55:02 UTC: 25 old runs, be5007e9 to 12760173. One failure, 5aaa9257 (run 48997614841, of 12-12), raised a false ci_failed wake.
- 2026-12-30 15:00:37 UTC: 10 old runs, 13408200 to e05aa025. Two failures, 17a6255c and b2b07a61 (runs 44141345857 and 44141420535, both of 2026-11-17), raised two false wakes (m-2403, m-2404 on dalek-home).

Main's newest run (f287a037, 12-25) was green on 12-30, and nothing had been pushed since.

## Cause

`tick` in `crates/bridle-daemon/src/ci.rs`: the first look marks only the commits in that one list (`RUN_LIMIT` = 50) as history. On later ticks any sha missing from `st.seen` counts as new, whatever its age. Most likely `gh run list` now and then returns a list holding older runs than usual (inferred from the bursts; the reply itself was not captured. The same command a few minutes later returned the right newest runs).

## Suggested fix

Remember the newest `pushed_order` of the first look in `State`. On later ticks, an unseen commit whose `pushed_order` is below it is history: insert it in `seen` as `None` and announce nothing. Run ids only grow, so a real new push is always above it. Commits already in `seen` keep today's behaviour (a re-run that changes the conclusion is still reported).

## Acceptance

- A test in ci.rs: first look sees runs 10 and 11; a later look returns unseen failed runs 1 and 2; no ci.completed event and no message is sent.
- Existing tests stay green, in particular `every_run_between_polls_is_recorded_and_first_failure_wakes` and `an_older_commit_never_replaces_a_newer_result`.

Out of scope: br-8xas (re-run results), the run limit, any retry of odd lists.

Model: Haiku; a small change in one file.
