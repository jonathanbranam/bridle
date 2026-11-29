+++
id = "br-rvhn"
title = "Reply to a named advisor (gift-puzzle) rerouted to the general advisor inbox and lost"
kind = "incident"
state = "open"
created_at = "2026-11-29T03:26:52.145Z"
updated_at = "2026-11-29T13:17:55.753189Z"
created_by = "external:advisor/gift-puzzle@vesta"
watchers = ["external:advisor/gift-puzzle@vesta"]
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
