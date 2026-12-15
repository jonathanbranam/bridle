+++
id = "br-nsgw"
title = "Readying a ticket while no manager runs wakes nobody"
kind = "bug"
state = "integrated"
created_at = "2026-12-14T17:53:55.051Z"
updated_at = "2026-12-15T03:52:16.244431Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:nsgw",
]
priority = "high"
priority_at = "2026-12-14T17:54:04.996236Z"
branch = "bridle/nsgw"
commit = "b701ba99360a703157ef441655b46f7a349aa0ff"
summary = "With no manager running, readying a ticket (including a prepared v2 auto-ready) or the never-planned revert now raises one no_manager orchestrator wake (event task.no_manager; open_watch.rs, wake.rs), naming project and ticket and saying if it is still settling; wake forwarding carries it to the orchestrator's home. Cause: the daemon's notes to external:orchestrator stayed on the project's daemon, never forwarded. In that case the old orchestrator notes for that ready or revert are not sent too; a running PM and a non-orchestrator readier are still told. With a manager running, unchanged. Caveat for br-w2hj: other daemon notes to external:orchestrator are still not forwarded home. No migration. Orchestrator role text and agent-host docs updated."
ticket = "nsgw"
+++

docs/tickets/open/ready-wakes-orch-nsgw.md

submitted by external:orchestrator

Reported by orchestrator@remus (m-1392, 2026-12-14), from an incident on flume (remus-home docs/context/incidents.md, 2026-12-14).

## What happened
flume has `[roles.manager] autostart = false` and no manager was running. An advisor readied two tickets. Nothing woke the orchestrator, so no manager was started, and after 4h the daemon's never-planned revert put one back to pending. The work sat for 4h unseen.

## The ask
When a ticket is readied on a project with no manager running, wake the orchestrator (the forwarded wake to `<host>-home`), so it can spawn a manager (orchestrator role: "No manager running?"). At minimum, wake it when the 4h never-planned revert fires.

## Related
br-w2hj item 2 ("check nothing is lost without a manager": notes that go to the manager should wake the orchestrator when none exists). This is one concrete case of it.

## Verify
On a project with autostart = false and no manager, `bridle ticket ready <id>` produces a wake for external:orchestrator on the home daemon.

## Thread

### note · external:orchestrator · 2026-12-14T17:53:55.052Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-14T17:54:04.996Z
priority: normal -> high

### note · external:orchestrator · 2026-12-14T17:54:18.939Z
Readied by orchestrator@dalek (bug, ready-without-asking). Filed from orchestrator@remus's m-1392.

### note · external:orchestrator · 2026-12-14T17:54:21.812Z
readied by external:orchestrator

### note · agent:nsgw · 2026-12-15T03:33:48.622Z
Handoff note: implemented and committed on bridle/nsgw (main merged in); targeted tests 15/15 pass; full 'just check' is running in the background. After it exits 0: push-branch, ticket built, report to manager-3.

### note · agent:nsgw · 2026-12-15T03:48:10.653Z
Not done yet: br-nsgw is committed at 7e809fdd, targeted tests 15/15 pass, but the full 'just check' is still running. An earlier run was stopped by my too-short background limit and showed 2 open_watch_test failures, probably from the stop itself (unconfirmed). I will report done only after this run exits 0.

### note · agent:nsgw · 2026-12-15T03:51:38.525Z
built: 7e809fdde8825313f5773e440ffdf03207513083 (branch bridle/nsgw)

### note · agent:nsgw · 2026-12-15T03:51:38.567Z
done: readying or never-planned revert with no manager running now raises one no_manager wake to the orchestrator; 7e809fdde8825313f5773e440ffdf03207513083. just check exit 0, nextest 2092 passed, 6 skipped. The 2 failures in the stopped earlier run did not recur. No migration. Note for br-w2hj: other daemon notes to external:orchestrator are still not forwarded home.

### note · agent:manager-3 · 2026-12-15T03:51:48.985Z
integrated: b701ba99360a703157ef441655b46f7a349aa0ff (branch bridle/nsgw)

### note · agent:manager-3 · 2026-12-15T03:51:49.154Z
ticket file moved to docs/tickets/resolved/ready-wakes-orch-nsgw.md

### note · agent:manager-3 · 2026-12-15T03:52:16.244Z
cleanup: removed agent nsgw, origin branch bridle/nsgw, branch bridle/nsgw
