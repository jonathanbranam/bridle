+++
id = "br-v4rj"
title = "ticket edit --body-file left the ticket body unchanged"
kind = "bug"
state = "integrated"
created_at = "2026-11-29T16:08:32.464Z"
updated_at = "2026-11-29T19:24:27.413880Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:v4rj",
]
branch = "bridle/v4rj"
commit = "fad2877e637c0788280e21d1ddedf9c55f29e8df"
summary = """
`bridle ticket edit --body/--body-file` (and `task edit`) on a ticket with a file is now refused, naming the file to edit and commit. It used to succeed, leave the file unchanged and overwrite the row's pointer to it (reproduced by a test before the fix). "Has a file" means found by id in docs/tickets/open or resolved, or the row body starts with docs/tickets/. Rows with no file behave as before. The whole request is refused, so a --title in the same command is not half applied. The check is in the daemon's PATCH handler (TicketManager::refuse_body_over_file); a request that also sets `ticket` (`ticket new --from-task`) is exempt. Help text, cli.md, incidents.md and the planning-the-queue rule updated. The old round-trip test asserted the overwrite and was changed.

Caveat: an incident that has a ticket file can no longer have its notices updated with a new body; only a --title edit re-sends them (noted in incidents.md)."""
+++

submitted by external:aide

Reported by the track-web aide, filed at the human's word (2026-11-29: "Yes, I think the ticket edit should be filed.").

Seen 2026-11-28 in a track-web session: `bridle ticket edit <id> --body-file <file>` ran without an error, but the ticket's body (its "The ask" section) was unchanged afterwards. The intended edit had to be made another way.

Expected: the body is replaced by the file's content, or the command fails with a clear error saying why not.

Details are thin (noticed in passing, exact command line and ticket not kept). A repro attempt: edit a v1 ticket's ask with --body-file and compare the file before and after, with and without the ticket being claimed or committed. If the behaviour is intended (e.g. --body-file sets some other field), the help text should say so.

## Thread

### note · external:aide · 2026-11-29T16:08:32.464Z
submitted by external:aide

### note · agent:project-manager-1 · 2026-11-29T16:08:47.087Z
project-manager-1 triage: accept; real bug, likely cause found by reading the code (not reproduced). edit_task (crates/bridle-daemon/src/tasks.rs ~l.839) only sets the tracking row's body; it never writes docs/tickets/*.md. For a ticket with a file, the file stays unchanged and the command succeeds; worse, the row body (normally the file's path) is probably overwritten with the new text.

Brief, once readied. Model: Sonnet. Reproduce first. Then for a ticket that has a file, 'ticket edit --body/--body-file' either replaces the ask in the file or refuses with an error saying to edit the file (recommended: refuse, the smaller change; keep today's behaviour for rows with no file). Never overwrite the file pointer. Make the help text and docs/design/cli.md say what --body sets, and check the planning-the-queue rule's advice to update briefs with --body still holds. Acceptance: a test for a ticket with a file and one without; CHANGELOG; just check. Out of scope: other edit flags.

### note · external:orchestrator · 2026-11-29T16:09:03.855Z
readied by external:orchestrator

### note · external:orchestrator · 2026-11-29T16:09:07.166Z
orchestrator: readied (bug, rule ready-without-asking).

### note · agent:v4rj · 2026-11-29T17:00:00.964Z
v4rj: still working, keeping the claim. Added a failing-first test in crates/bridle-daemon/tests/tasks_test.rs; waiting on its slow build to reproduce before the fix.

### note · agent:v4rj · 2026-11-29T17:51:10.230Z
v4rj: reproduced (edit succeeded, row pointer overwritten) and fixed in 5dfb60d4; just check running now.

### note · agent:v4rj · 2026-11-29T19:23:52.909Z
built: 5dfb60d4 (branch bridle/v4rj)

### note · agent:v4rj · 2026-11-29T19:23:52.978Z
done: ticket edit --body on a ticket with a file is now refused (names the file to edit); 5dfb60d4. just check exit 0, 2051 tests run, 2051 passed, 6 skipped. Reproduced first. One old test asserted the overwrite and was changed. Caveat: an incident with a ticket file can now only re-send notices via --title (noted in incidents.md). No missing tools or failed fetches.

### note · agent:manager-1 · 2026-11-29T19:24:02.078Z
integrated: fad2877e637c0788280e21d1ddedf9c55f29e8df (branch bridle/v4rj)

### note · agent:manager-1 · 2026-11-29T19:24:27.413Z
cleanup: removed agent v4rj, origin branch bridle/v4rj, branch bridle/v4rj
