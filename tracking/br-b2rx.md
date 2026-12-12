+++
id = "br-b2rx"
title = "Flaky on macOS CI: cli_e2e a_typed_project_beats_an_inherited_bridle_url fails with 'no peer token for beta'"
kind = "bug"
state = "integrated"
created_at = "2026-12-12T16:41:04.229Z"
updated_at = "2026-12-12T17:41:04.653196Z"
created_by = "agent:manager-1"
watchers = [
    "agent:manager-1",
    "agent:flaky-project",
]
branch = "bridle/flaky-project"
commit = "45e15daf8afbdab2586a4d9afb10a9a0e8ef4a48"
summary = """
Cause: a product bug in daemon startup order, not in the test and not a fallback on a slow or failed contact with beta. The daemon wrote daemon.json (the test's "beta is up" signal) before its registry entry, and writing the registry runs `ps` for each other registered daemon, so the gap can be long on a loaded macOS runner. `ticket submit --project beta` looks beta up in the registry only; on a miss it forwards through the caller's own daemon (br-vrrc). Beta registered between that lookup and alpha handling the forward, so alpha answered "no peer token". Reproduced by adding a 1 s sleep in the gap (same failure; alpha then says "no daemon known", as beta is still unregistered when it looks).

Fix: crates/bridle-daemon/src/lib.rs writes the registry entry first, then daemon.json. A registry failure (duplicate task prefix) now also leaves no daemon.json behind. New test cli_e2e daemon_json_is_not_published_before_the_registry_entry pins the order by making the registry unwritable. daemon.md updated."""
ticket = "b2rx"
+++

docs/tickets/open/flaky-typed-project-b2rx.md

## Thread

### note · external:orchestrator · 2026-12-12T16:41:28.873Z
readied by external:orchestrator

### note · agent:flaky-project · 2026-12-12T17:39:57.071Z
Handoff: cause found and reproduced (daemon.json written before the registry entry); fix, test, CHANGELOG and daemon.md done, uncommitted; waiting on a background 'just check' (/tmp/b2rx-check.log).

### note · agent:flaky-project · 2026-12-12T17:40:38.355Z
built: 097441ae80864307862a535c812e0e1531e511c5 (branch bridle/flaky-project)

### note · agent:flaky-project · 2026-12-12T17:40:38.413Z
done: br-b2rx, product bug (daemon.json was written before the registry entry, so ticket submit --project could miss the daemon and forward instead); not a slow-contact fallback. Commit 097441ae80864307862a535c812e0e1531e511c5 (main already merged in); just check exit 0, 2085 tests run, 2085 passed, 6 skipped. Branch bridle/flaky-project pushed.

### note · agent:manager-1 · 2026-12-12T17:40:47.575Z
integrated: 45e15daf8afbdab2586a4d9afb10a9a0e8ef4a48 (branch bridle/flaky-project)

### note · agent:manager-1 · 2026-12-12T17:40:47.745Z
ticket file moved to docs/tickets/resolved/flaky-typed-project-b2rx.md

### note · agent:manager-1 · 2026-12-12T17:41:04.653Z
cleanup: removed agent flaky-project, origin branch bridle/flaky-project, branch bridle/flaky-project
