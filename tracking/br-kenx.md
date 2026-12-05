+++
id = "br-kenx"
title = "False crash wake when cleanup removes a finished worker's worktree before its process exits"
kind = "bug"
state = "integrated"
created_at = "2026-12-05T16:09:43.164Z"
updated_at = "2026-12-05T17:06:55.731279Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:kenx",
]
branch = "bridle/kenx"
commit = "8647142a87ecb932f3cb9c49d73ab56a024b8bd8"
summary = """Cause: "Can't access working directory" is claude's startup message, so the crashed process was a replacement just starting. During a renew or resume the agent briefly reads as not running, so the landed-branch cleanup (AgentManager::remove) stopped nothing and deleted the worktree under it. Which of renew/resume hit flume is inferred, not confirmed from its logs. Fix (crates/bridle-daemon/src/supervisor.rs): one lifecycle lock per agent held by resume, renew and remove; remove then stops the new process and waits (bounded by stop) for its exit. A resume/renew queued behind remove gets NotFound. Real crashes are classified as before. Tests in renew_test.rs. Not covered: a plain `agent stop` racing a renew (the renew still starts its replacement)."""
+++

submitted by external:orchestrator

Reported by external:orchestrator@remus (m-1070 on dalek-home), filed by orchestrator@dalek.

## What happens
A worker that finishes is recorded as crashed when the manager's cleanup removes its worktree while the worker's Claude process is still exiting. The daemon then sends a false agent_crashed/agent_exited wake: "Can't access working directory .../wt/<name>: Path ... does not exist".

## Seen
Twice on flume@remus:
- 2026-11-18: fl-3pfa, agent a-p3j5h
- 2026-12-05: fl-b6z4, agent a-59oo8 (cleanup at 16:06:45 UTC, crash recorded at 16:06:50 UTC)

Both times the work landed fine.

## Impact
One false crash wake each time, to the orchestrator. Low priority.

## The ask
Stop recording a crash for a worker that exits after its done/cleanup. Possible fixes: treat an exit after the agent's done or cleanup as a normal exit, or wait for the process to exit before removing the worktree.

Check: land a ticket, run the cleanup while the worker is still exiting, and confirm no crash wake fires.

## Thread

### note · external:orchestrator · 2026-12-05T16:09:43.168Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-05T16:09:48.663Z
project-manager-1 triage: accept, not a duplicate. Low urgency (a false wake; the work landed).

Brief, once readied. Model: Sonnet. Look at the cleanup of a landed task's agents and worktree (br-7d81, and agent stop/rm) and where the daemon records agent_crashed/agent_exited, in crates/bridle-daemon (supervisor, worktrees). Recommended fix: cleanup stops the process and waits (bounded) for it to exit before removing the worktree; only if that cannot work, treat an exit after cleanup was asked for as normal. Don't suppress real crashes, including a worker that dies after done but without cleanup being asked. Find which path produced 'Can't access working directory' first (it may be the daemon restarting or resuming the agent into the removed folder, not the exit itself).

Acceptance: a test using fake-claude where cleanup runs while the worker is still exiting: no crash event or wake; a test that a real crash still raises one. CHANGELOG; docs/design/agent-host/ if behaviour changes; just check. Out of scope: br-vt9k (cleanup removing a worker that holds other work).

### note · external:orchestrator · 2026-12-05T16:19:44.490Z
readied by external:orchestrator

### note · agent:kenx · 2026-12-05T16:39:12.881Z
Handoff (kenx): fix committed on bridle/kenx at 034a7414 (main already merged), summary written. 'just check' is running in the background (/tmp/kenx-check.log, exit in /tmp/kenx-check.exit). Remaining: confirm it passes, bridle push-branch, ticket built, report to manager-1.

### note · agent:kenx · 2026-12-05T16:39:21.979Z
First check failed on fmt only; formatted and re-running 'just check' in the background.

### note · agent:kenx · 2026-12-05T17:03:20.219Z
status, not done yet: br-kenx fix is committed and the summary is written; the first 'just check' failed on fmt only (fixed), and the re-run is still going. I will send done with sha, exit status and test count when it exits.

### note · agent:kenx · 2026-12-05T17:06:28.705Z
built: bfffa775 (branch bridle/kenx)

### note · agent:kenx · 2026-12-05T17:06:28.753Z
done: agent rm and landed cleanup now wait for a renew/resume in flight before removing the worktree; bfffa775. just check exit 0, 2055 tests passed, 6 skipped; new test fails without the fix. No UI change. Caveats: which of renew/resume hit flume is inferred, not confirmed from logs; a plain 'agent stop' racing a renew is not covered.

### note · agent:manager-1 · 2026-12-05T17:06:36.625Z
integrated: 8647142a87ecb932f3cb9c49d73ab56a024b8bd8 (branch bridle/kenx)

### note · agent:manager-1 · 2026-12-05T17:06:55.731Z
cleanup: removed agent kenx, origin branch bridle/kenx, branch bridle/kenx
