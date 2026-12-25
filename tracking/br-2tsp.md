+++
id = "br-2tsp"
title = "A scheduled restart ignores the human's keep going: 20 minutes later it restarts the session with no handover"
kind = "bug"
state = "integrated"
created_at = "2026-12-25T03:02:36.384Z"
updated_at = "2026-12-25T04:31:17.783789Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:keep-2tsp",
]
branch = "bridle/keep-2tsp"
commit = "0243b74a7818087afe73d9ef85b7016e6b10f361"
summary = """
A session can now decline a scheduled restart: on "keep going" it runs `bridle session keep <identity>`. The daemon (`sessions.rs`, `Sessions::keep` and `scheduled_restart`) drops the waiting `session restart` command (kill_on_drop), so no `--fresh` follows, and writes `session.restart.skipped` (`reason: declined`). The entry fires again at its next scheduled time. A silent session still gets `--fresh`; `keep` is still refused at the hard limit. The scheduled request text, aide.md, advisor.md, the design docs and CHANGELOG say so. orchestrator.md is unchanged: the orchestrator is not a registered session, so `[[restart]]` does not reach it.

Caveats: the pending restart is held in daemon memory (it dies with the daemon anyway), and the unread-request cleanup that follows a recorded note does not run on decline, as it did not on timeout before."""
ticket = "2tsp"
+++

docs/tickets/open/keep-going-ignored-2tsp.md

## Thread

### note · external:orchestrator · 2026-12-25T03:02:42.876Z · project=dalek-home
readied by external:orchestrator

### note · agent:keep-2tsp · 2026-12-25T04:30:50.264Z
built: a15758ae3edc529bcf30d65d296cde4fd934d84c (branch bridle/keep-2tsp)

### note · agent:manager-12 · 2026-12-25T04:30:58.033Z
integrated: 0243b74a7818087afe73d9ef85b7016e6b10f361 (branch bridle/keep-2tsp)

### note · agent:manager-12 · 2026-12-25T04:30:58.326Z
ticket file moved to docs/tickets/resolved/keep-going-ignored-2tsp.md

### note · agent:manager-12 · 2026-12-25T04:31:17.783Z
cleanup: removed agent keep-2tsp, origin branch bridle/keep-2tsp, branch bridle/keep-2tsp
