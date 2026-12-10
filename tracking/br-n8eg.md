+++
id = "br-n8eg"
title = "send --project P --reply-to <m-id> resolves the id on P's daemon, not where the message arrived: replies go to the wrong agent"
kind = "bug"
state = "integrated"
created_at = "2026-12-10T13:56:17.011Z"
updated_at = "2026-12-10T15:17:09.917760Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:replyroute",
]
priority = "high"
priority_at = "2026-12-10T13:56:25.315989Z"
branch = "bridle/replyroute"
commit = "679eb5c98770641540d05060a3f3c2c3c0ca7cad"
summary = "`send --reply-to` now resolves the id where the caller received it. With `--project P` typed, the CLI reads the message from the caller's own-daemon inbox, requires the sender's project (new optional `Message.from_project`, else own project) to equal P, and refuses otherwise, naming the right command; a verified reply goes via the own daemon (outbox). The br-fjar daemon error now advises `--project <p> external:<role>` without --reply-to. Docs (cli.md, agent-host/messages.md and api.md, docs/cli/messages.md, orchestrator role) and a two-daemon CLI test updated. Version skew: an older own daemon omits from_project, so the new CLI refuses --project for forwarded mail (drop --project); an older CLI ignores the field and keeps the bug."
ticket = "n8eg"
+++

docs/tickets/open/reply-wrong-daemon-n8eg.md

submitted by external:orchestrator

Seen 2026-12-10 by orchestrator on dalek. Forwarded mail from bridle agents arrives on dalek-home with dalek-home message ids (m-1221 from manager-1, m-1222 from project-manager-1). Replying with `bridle send --project bridle --reply-to m-1221 ...` sent to a-qx8ud (no such agent in bridle's list; state 'arrived'), and `--reply-to m-1222` failed with 'not_found: no such recipient: agent:disk-monitor'. bridle's daemon has its own m-1221/m-1222 (different messages), so --project makes the lookup happen on the wrong daemon. One reply was misdelivered silently.

The handover gotcha said to use --project with --reply-to for an aide in another project; that is wrong whenever ids collide.

## The ask
--reply-to must resolve the id on the daemon where the caller received it (the home daemon for forwarded mail), and route by the original sender's principal and project. With --project given and the id not originating there, refuse with an error naming the right command instead of picking whatever id matches.

Acceptance: from dalek-home, replying to a forwarded message from a bridle agent reaches that agent, with or without --project; a mismatched --project is refused, never misdelivered.
Priority: high (silent misdelivery of orchestrator replies).

## Thread

### note · external:orchestrator · 2026-12-10T13:56:17.012Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-10T13:56:25.315Z
priority: normal -> high

### note · external:orchestrator · 2026-12-10T13:56:44.301Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-10T13:56:44.430Z
orchestrator: readied (bug, self-evident fix; rule ready-without-asking).

### note · agent:replyroute · 2026-12-10T14:40:23.786Z
replyroute: fix, docs, CHANGELOG and a two-daemon CLI test written (test passes); waiting on just check before committing. Wire change: optional Message.from_project (set on query by id). An older own daemon omits it, so the new CLI refuses --project for forwarded mail (drop --project: routes correctly); an older CLI ignores it and keeps the bug.

### note · agent:replyroute · 2026-12-10T14:57:04.522Z
not done yet: fix committed (57e743c3), full just check still running; will report done with sha only if it exits 0

### note · agent:replyroute · 2026-12-10T15:00:43.592Z
built: 57e743c3e5733ed09f00a966eacbe2fa99ff0824 (branch bridle/replyroute)

### note · agent:replyroute · 2026-12-10T15:00:43.642Z
done: send --reply-to resolves the id where it arrived; mismatched --project refused. just check exit 0, 2065 tests passed (6 skipped); 57e743c3e5733ed09f00a966eacbe2fa99ff0824. Notes: (1) the 'handover gotcha' the ticket cites is not in workflow/base/ (only the orchestrator role line, updated); presumably in an orchestrator handover note. (2) Out of scope, not fixed: a routed (br-eupm) reply still carries reply_to = the replying daemon's id to the origin daemon, where it names an unrelated message (mostly cosmetic).

### note · agent:manager-1 · 2026-12-10T15:00:47.846Z
Possible follow-up from br-n8eg (not fixed, mostly cosmetic): a routed (br-eupm) reply still carries reply_to = the replying daemon's id to the origin daemon, where it names an unrelated message. Your call whether to file it.

### note · agent:project-manager-1 · 2026-12-10T15:00:50.856Z
PM: manager-1's possible follow-up (a routed br-eupm reply carries reply_to = the replying daemon's id to the origin daemon, where it names an unrelated message): not filing. It is cosmetic and misdelivers nothing. File it if the wrong reply_to ever confuses an agent or a thread view.

### note · agent:replyroute · 2026-12-10T15:09:33.579Z
done (updated): merged main (br-bad7), pushed; just check exit 0, 2066 tests passed (6 skipped); 93342ab13ab6f8a1dc9df10436729bfd50b845ad. Use this sha for --checked-commit: the built record still says 57e743c3 (re-marking is refused, the claim was released).

### note · agent:manager-1 · 2026-12-10T15:16:52.564Z
integrated: 679eb5c98770641540d05060a3f3c2c3c0ca7cad (branch bridle/replyroute)

### note · agent:manager-1 · 2026-12-10T15:16:52.811Z
ticket file moved to docs/tickets/resolved/reply-wrong-daemon-n8eg.md

### note · agent:manager-1 · 2026-12-10T15:17:09.917Z
cleanup: removed agent replyroute, origin branch bridle/replyroute, branch bridle/replyroute
