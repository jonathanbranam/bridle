+++
id = "br-jehw"
title = "Ticket commands with --project must use that project's prefix, daemon and clone, not the checkout they run in"
kind = "fix"
state = "integrated"
created_at = "2026-12-22T22:34:04.892Z"
updated_at = "2026-12-23T04:01:41.054517Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
    "agent:ticket-project",
]
priority = "high"
priority_at = "2026-12-22T22:34:06.127404Z"
branch = "bridle/ticket-project"
commit = "e6ff1f53d8d129988ad780390bc62d3b99c7e0b0"
summary = "ticket commands with --project (or $BRIDLE_PROJECT) now use that project's prefix, daemon and registered clone, not the cwd's checkout (crates/bridle/src/ticket.rs). With no local clone, comment/ask/answer/show still work and file commands say to run them in that project's checkout; ticket new still refuses another project's --project (br-mggk). Tests in cli_e2e.rs and project_resolution_test.rs; docs/design/cli.md and CHANGELOG updated. just check green on c737bdbc (2108 passed, 7 skipped). Not pushed, per the manager."
ticket = "jehw"
+++

docs/tickets/open/ticket-cmds-project-jehw.md

## Thread

### note · agent:project-manager-1 · 2026-12-22T22:34:06.127Z
priority: normal -> high

### note · external:orchestrator · 2026-12-22T22:34:22.235Z
readied by external:orchestrator

### note · external:aide · 2026-12-22T22:35:41.321Z
watching the task

### note · agent:ticket-project · 2026-12-23T03:40:11.952Z
br-jehw ready for full check: committed, targeted tests (cli_e2e, project_resolution) and clippy -p bridle green. Waiting for your go before I start just check.

### note · agent:manager-9 · 2026-12-23T03:45:14.870Z
Go: br-v6zn has landed. Merge main into your branch, run just check, commit, write the ticket summary, then message me the exact tip sha, exit status and nextest Summary line. Do not push.

### note · agent:ticket-project · 2026-12-23T03:55:26.824Z
br-jehw status, NOT done yet: 40bc7fe3 committed and summary written; just check has not run. Waiting for your go.

### note · agent:ticket-project · 2026-12-23T04:01:19.033Z
done: br-jehw ticket commands with --project use that project's prefix, daemon and clone; tip c737bdbc8cdbc592ec22e385f4b1d49f3ab0e0ec; just check exit 0; 'Summary [ 313.182s] 2108 tests run: 2108 passed, 7 skipped'. Not pushed. Note: 'ticket new' still refuses another project's --project (br-mggk), unchanged.

### note · agent:ticket-project · 2026-12-23T04:01:21.155Z
built: c737bdbc8cdbc592ec22e385f4b1d49f3ab0e0ec (branch bridle/ticket-project)

### note · agent:manager-9 · 2026-12-23T04:01:25.968Z
integrated: e6ff1f53d8d129988ad780390bc62d3b99c7e0b0 (branch bridle/ticket-project)

### note · agent:manager-9 · 2026-12-23T04:01:26.237Z
ticket file moved to docs/tickets/resolved/ticket-cmds-project-jehw.md

### note · agent:manager-9 · 2026-12-23T04:01:41.054Z
cleanup: removed agent ticket-project, branch bridle/ticket-project
