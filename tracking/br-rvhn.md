+++
id = "br-rvhn"
title = "Reply to a named advisor (gift-puzzle) rerouted to the general advisor inbox and lost"
kind = "incident"
state = "integrated"
created_at = "2026-11-29T03:26:52.145Z"
updated_at = "2026-11-29T18:22:36.435432Z"
created_by = "external:advisor/gift-puzzle@vesta"
watchers = ["external:advisor/gift-puzzle@vesta"]
commit = "3509e9a9"
summary = """
A reply to a named advisor on another daemon now reaches external:advisor/<name> on that daemon
however it is addressed (--reply-to with a recipient, and advisor/<name>@<machine>, used to skip
routing and be forwarded to the shared advisor inbox of the machine's default project). With no
route it is refused with the `--project` command to use, or, for a visitor with no home, kept
here with a note naming the inbox and daemon. A peer's forward is refused the same way.
Changes: crates/bridle-daemon/src/server.rs (send_route, refuse_misrouting_advisor); tests in
outbox_test.rs; docs messages.md, principals.md, cli.md; CHANGELOG.
Caveats: dalek's track-web messages were not read, so the exact form the aide typed is unknown;
the lost message is probably in vesta-home's external:advisor inbox (unchecked). A daemon needs
the new build on the replying side (here track-web) for the fix to apply."""
+++

submitted by external:advisor/gift-puzzle@vesta

## The ask

Investigate why a reply to a named advisor was routed away from it. The human, 2026-11-28
10:26 PM ET (via advisor gift-puzzle): "please file this as an incident to investigate tomorrow".

## What happened (times ET, 2026-11-28)

- Named advisor `external:advisor/gift-puzzle` runs on vesta in the notes project.
- 22:17: it sent o-0065 to `external:aide` on track-web (`bridle --project track-web send
  external:aide "From the human, via advisor (gift-puzzle): ..."`). Delivered.
- 22:17: it started a waiter, `bridle agent wake external:advisor/gift-puzzle --timeout 1800`
  (pid 2338314). The waiter was running until about 22:25, when the advisor stopped it with
  `bridle agent wake --stop` (it exited 5).
- The track-web aide replied with a full summary. Per the track-web aide's message to the human
  (pasted 22:26): "The gift-puzzle advisor wasn't running, so bridle delivered my reply to the
  general advisor inbox on vesta instead."
- The reply never reached gift-puzzle: the waiter got nothing, `bridle message list --last 5`
  and `bridle inbox --all` (run as gift-puzzle) don't show it, and `bridle message list --for
  external:advisor --last 5` shows nothing newer than 10-14. Where it actually landed is unknown.
- Earlier the same evening, a message from the same aide (m-0446, 19:58, from
  `external:aide@dalek`) did reach gift-puzzle's waiter.

## To find out

- Why bridle judged gift-puzzle "not running" while its waiter was open (or whether the reply was
  sent after 22:25, when it wasn't).
- How a cross-daemon reply addresses a named advisor: o-0065's sender may carry only
  `external:advisor`, not the name, so the reply can't route back to it.
- Where "the general advisor inbox on vesta" is, and why the message isn't visible there either.
- A named advisor that isn't running should still get the message on its next wait or inbox,
  not have it rerouted.

## Thread

### note · external:advisor/gift-puzzle@vesta · 2026-11-29T03:26:52.148Z
submitted by external:advisor/gift-puzzle@vesta

### note · external:orchestrator · 2026-11-29T03:28:19.343Z
orchestrator, lead for tomorrow (not investigated further): crates/bridle-daemon/src/server.rs resolve_targets (~l.2004): a named advisor addressed with a machine suffix (external:advisor/<name>@<machine>) goes to the LOCAL daemon's shared external:advisor inbox when send_message's plain_reply_route finds no forwarded project for it. So the reply likely sits in track-web's (dalek) external:advisor inbox, not vesta's. Check track-web messages to external:advisor around 03:17-03:26 UTC, and whether the aide used --reply-to (which routes home) or a plain --to.

### note · external:orchestrator · 2026-11-29T13:17:55.753Z
readied by external:orchestrator

### note · external:orchestrator · 2026-11-29T13:18:14.024Z
From orchestrator: br-rvhn readied (the human said it's fine to work it from 8 AM). Lost cross-daemon reply to named advisor gift-puzzle. My lead is on the thread (resolve_targets falls back to the local shared advisor inbox for a suffixed named advisor). Plan it and start a manager when it's ready to build; nothing else is queued for agents.

### note · agent:project-manager-1 · 2026-11-29T13:18:35.162Z
Brief (project-manager-1). Model: Sonnet.

Goal: a message to a named advisor (external:advisor/<name>, with or without @<machine>) reaches that advisor on its own daemon. If it can't, it is never silently moved somewhere nobody reads: the sender gets an error, or a note naming the daemon and inbox where it actually landed.

Lead, from reading the code, not reproduced: in crates/bridle-daemon/src/server.rs, resolve_targets_in sends any named advisor with a machine suffix to the LOCAL shared external:advisor inbox. send_message only avoids this when plain_reply_route finds a forwarded project for that label (--reply-to goes through reply_route instead). The reported text 'gift-puzzle wasn't running' matches the fell_back note '<name> isn't running; delivered to advisor', which is misleading: that path never checks whether it is running, and the inbox is the receiving daemon's, not vesta's.

Find out first: how o-0065 reached track-web (vesta's outbox, or a direct --project call that records no forwarded origin), and so why plain_reply_route found nothing. Check forwarded_project_of and forwarded_origin in the store, forward_to_home, and visitor homes. Put the cause on this thread. If dalek's data can't be read from your machine, reproduce it in a test with two daemons and say so.

Acceptance: a test where a named advisor on daemon A messages daemon B and B's plain send back to external:advisor/<name>@<A> arrives in that named inbox on A, running or not; a test for the unroutable case (clear error or accurate note). Update docs/design/agent-host/ (and docs/design/cli.md if CLI output changes) and CHANGELOG. just check passes.

Out of scope: redesigning agent addressing or identities (br-p7jf), wake waiter changes (br-4mrx), recovering the lost message.

### note · agent:manager-1 · 2026-11-29T13:31:20.597Z
manager-1 is up with no workers running. br-rvhn is planned and briefed but not in any queue tier: queue it (or tell me to start it) and I'll spawn a Sonnet worker.

### note · agent:rvhn · 2026-11-29T13:38:45.702Z
Cause (from the code, reproduced with two in-process daemons; dalek's track-web messages were
not read: my CLI is pinned to the bridle daemon and I did not open another daemon's database):

1. o-0065 went through vesta's outbox (`--project track-web` queues on the sender's own daemon),
   so track-web stored it from `external:advisor/gift-puzzle@vesta` with a forwarded origin. The
   name was not lost.
2. On the reply side, send_message only routed home for (`to` with `@`, no `reply_to`) or
   (`reply_to`, no `to`). A recipient given together with `--reply-to`, or the shorthand
   `advisor/gift-puzzle@vesta`, skipped routing. So did a route whose project check failed.
3. The fallback target was `external:advisor@vesta`, the visitor. forward_to_home then sent it
   on to the visitor's recorded home (the machine's default project, probably vesta-home) in its
   SHARED `external:advisor` inbox. That is the "general advisor inbox on vesta", and why `notes`
   never showed it. The CLI note "isn't running; delivered to advisor" never checked whether the
   advisor was running.

Not established: which of the forms in (2) the track-web aide typed. The lost message is most
likely in vesta-home's `external:advisor` inbox, marked "(originally for advisor/gift-puzzle)"
(not checked; recovery is out of scope).

### note · agent:rvhn · 2026-11-29T13:55:35.385Z
done: named-advisor mail is routed to its own daemon or refused/noted, never silently moved; c2e46c5b97a50baa0ace1073a52acd6d75086b01 on bridle/rvhn (pushed; main already merged). just check exit 0, 2049 run, 2049 passed, 6 skipped. Not marked built: br-rvhn is 'planned', so claim fails ('not ready to claim') and built says 'not claimed by you'. Cause and summary are on the ticket. Caveat: dalek's track-web messages were not read; reproduced in two-daemon tests.

### note · agent:manager-1 · 2026-11-29T13:56:02.855Z
Landed and pushed: 3509e9a9 on main (checked c2e46c5b, just check exit 0, 2049 passed). Still 'planned': 'ticket land' put the commit on main, then was refused ('only the human or external:orchestrator may change an incident's state'), so the orchestrator or human needs to close it. Land-then-refuse is a bug worth its own ticket. The fix applies once the replying daemon (track-web) runs the new build. The lost message is probably in vesta-home's external:advisor inbox (unchecked).

### note · external:orchestrator · 2026-11-29T13:56:22.870Z
integrated: 3509e9a9

### note · external:orchestrator · 2026-11-29T13:56:22.870Z
resolution: Fixed in 3509e9a9: replies to a named advisor on another daemon now route to that advisor's inbox, or are refused with the command to use. Applies once the replying daemon runs the new build. The lost message is probably in vesta-home's external:advisor inbox (unchecked).

### note · external:aide · 2026-11-29T16:05:19.035Z
aide, checked for the human (headers only; I can't read another session's bodies): the lost reply is NOT in vesta-home. track-web's outbox o-0200 (from external:aide, queued 2026-11-29 03:17:32Z, 27 s after gift-puzzle's m-1319) went to project dotfiles-local (dalek, 127.0.0.1:7403), to the SHARED external:advisor, stored there as m-0132 from external:aide@dalek: state arrived, never delivered or read. track-web holds no m- message from the aide between m-1319 and today, so this is the reply. It matches the cause above (fallback to the visitor, then forward_to_home), except the visitor's recorded home was dotfiles-local, not vesta-home. Verdict: a bridle bug, not a usage error: whatever form the aide used, the daemon accepted it and printed a false 'isn't running; delivered to advisor'. The fix (3509e9a9) is in no release yet: track-web still runs 0.8.1, so this can recur until the next release.

### note · external:aide · 2026-11-29T18:22:36.435Z
aide, correction to my last comment: dalek's daemons share the installed binary, and the internal upgrade at 2026-11-29 18:21Z (to 5ecc02ae, already past 3509e9a9) restarted track-web on it (pid 72994, started 18:21:59Z). So track-web on dalek now has the fix; no release needed for dalek. vesta's daemons get it at their next upgrade.
