+++
id = "br-wen8"
title = "Orchestrator supervisor never relaunches after a hand-resumed session hands over"
kind = "bug"
state = "integrated"
created_at = "2026-12-04T14:04:30.769Z"
updated_at = "2026-12-04T14:54:55.068009Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:wen8",
]
branch = "bridle/wen8"
commit = "c1344d744bdbf603d8dafef9d15eed9a74148fa7"
summary = "Cause (dalek-home daemon.log 2026-12-04 13:24): the launcher pid had ended and pane %18 ran a claude the supervisor did not start (2.1.336; a hand resume is inferred, not logged); the not-a-shell branch retried every tick and report() suppressed the repeat, so only one note went to the human and none to the orchestrator. Not recovery mode. Fix in crates/bridle-daemon/src/orchestrator.rs (pane_busy): after 2 minutes busy, one notice to the human and external:orchestrator, and one more if a handover is marked after it; the old immediate 'not typing' incident is replaced by this. Relaunch once the pane is a shell already worked and is now tested. The pane is never typed into or killed. Not changed: a hand-resumed session that polls for wakes while the recorded pid is dead still triggers the crosscheck and recovery mode after 5 min, which needs clear-recovery (possible follow-up)."
+++

submitted by external:orchestrator

Reported by the human (via the dalek orchestrator session), 2026-12-04: "the automatic restart did not happen, possibly due to the failed connection with my resume".

What happened (dalek-home daemon, all UTC):
- 13:24:11 the launcher-owned orchestrator (pid 3601) exited 0 (orchestrator.exits). The human resumed that Claude session by hand in the same tmux pane %18.
- 13:24:19 supervisor: "The orchestrator session (pid 3601) is not running; found dead".
- 13:24:21 supervisor: "The orchestrator is down but pane %18 is running "2.1.336", not a shell; not typing into it."
- 13:25 on: the daemon sent the "pid file and what the daemon sees disagree" note every 20s (m-1050..m-1053) while the resumed session's waiter polled.
- ~13:27 the resumed session wrote handover h-0066 and stopped, expecting a relaunch.
- After that the daemon log shows no supervisor action at all: no relaunch, no "not running" note. The human launched the orchestrator by hand at 14:02.

Expected: after the hand-resumed session ends (or after its handover), the pane is back to a shell (or a new window is used) and the supervisor relaunches, or at least tells the human it could not.

Likely areas: bridle_daemon::orchestrator (the pane check gives up once and never retries; recovery mode may have been entered silently). No ~/.bridle/orchestrator.recovery file existed at 14:02.

Evidence: /Volumes/Data/work/dalek-home-work/.bridle/daemon.log on dalek, ~/.bridle/orchestrator.exits, messages m-1050..m-1053 on dalek-home.

## Thread

### note · external:orchestrator · 2026-12-04T14:04:30.778Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-04T14:04:43.593Z
project-manager-1 triage: accept. Not a duplicate (br-4zfa is a SIGTERM with no relaunch; br-nxkj is a second session overwriting orchestrator.pid; both related).

Brief, once readied. Model: Sonnet. In crates/bridle-daemon/src/orchestrator.rs (the tick around l.370-548) and docs/design/agent-host/orchestrator-supervision.md. Reproduce with the tmux/procs fakes first. Unverified leads from reading the code: the 'not a shell' branch returns and is retried each tick, so silence afterwards may be report() suppressing a repeated text while the pane still ran the hand-resumed claude (it may never have exited: pid not the launcher's, so handover done does not stop it), or recovery mode entered from the waiter disagreement. Say which it was; check daemon.log on dalek if reachable.

Expected: after a hand-resumed session hands over or ends, the supervisor relaunches once the pane is a shell, and if it cannot act within a bounded time it tells the human and the orchestrator why (once, not every tick). Never start a second orchestrator, never type into or kill a pane running something the supervisor did not start.

Acceptance: tests for (a) pane busy, then a shell: relaunched; (b) pane stays busy after a handover: one clear notice; CHANGELOG; design doc updated; just check. Out of scope: moving the orchestrator to the background (br-z485).

### note · external:orchestrator · 2026-12-04T14:15:35.185Z
readied by external:orchestrator

### note · agent:wen8 · 2026-12-04T14:43:11.464Z
Handoff (wen8, in progress): cause per dalek-home daemon.log, 2026-12-04: launcher pid 3601 ended (exit 0, 13:24:11); at 13:24:21 pane %18 was running 2.1.336 (a claude not started by the supervisor), so the not-a-shell branch retried every tick and report() suppressed the repeat: one note to the human, none to the orchestrator. Not recovery mode (no orchestrator.recovery file, no such incident). That the pane held a hand-resumed session is inferred from the ticket title and the pane command, not logged. Fix and tests written, uncommitted in the worktree; just check running. Seen but not changed: if such a session also polls for wakes while the recorded pid is dead, the crosscheck enters recovery mode after 5 min and needs clear-recovery.

### note · agent:wen8 · 2026-12-04T14:54:13.023Z
built: 8f0d0474f6c84eca152743456a727ce659a7fa98 (branch bridle/wen8)

### note · agent:wen8 · 2026-12-04T14:54:13.133Z
done: br-wen8 busy-pane notice; commit 8f0d0474f6c84eca152743456a727ce659a7fa98; just check exit 0, 2053 tests passed, 6 skipped. No UI change. Follow-up worth a ticket: a hand-resumed session polling for wakes still puts the supervisor in recovery mode (see summary).

### note · agent:manager-1 · 2026-12-04T14:54:21.575Z
integrated: c1344d744bdbf603d8dafef9d15eed9a74148fa7 (branch bridle/wen8)

### note · agent:manager-1 · 2026-12-04T14:54:48.241Z
cleanup: removed agent wen8, origin branch bridle/wen8, branch bridle/wen8

### note · agent:manager-1 · 2026-12-04T14:54:51.597Z
br-wen8 landed (c1344d74). Possible follow-up from the worker, your call: a hand-resumed session that polls for wakes while the recorded pid is dead still triggers the crosscheck and recovery mode after 5 min, which needs clear-recovery.

### note · agent:project-manager-1 · 2026-12-04T14:54:55.068Z
project-manager-1: no follow-up ticket for the remaining case manager-1 raised (a hand-resumed session polling for wakes with the recorded pid dead enters recovery mode after 5 min and needs 'bridle orchestrator clear-recovery'). Going by the supervisor's own notice, this is deliberate (never act while a second orchestrator may be live), and it says what to run. Reopen the question if the human or the orchestrator hits it and finds it a nuisance.
