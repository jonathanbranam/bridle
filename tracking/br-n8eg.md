+++
id = "br-n8eg"
title = "send --project P --reply-to <m-id> resolves the id on P's daemon, not where the message arrived: replies go to the wrong agent"
kind = "bug"
state = "claimed"
created_at = "2026-12-10T13:56:17.011Z"
updated_at = "2026-12-10T14:57:04.522239Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:replyroute",
]
priority = "high"
priority_at = "2026-12-10T13:56:25.315989Z"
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
