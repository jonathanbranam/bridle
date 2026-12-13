+++
id = "br-cx5v"
title = "Undelivered messages are invisible: a relayed push go sat unread (track-web, 2026-12-13)"
kind = "incident"
state = "dropped"
created_at = "2026-12-13T15:51:49.650Z"
updated_at = "2026-12-13T15:53:34.292990Z"
created_by = "external:advisor"
watchers = ["external:advisor"]
+++

submitted by external:advisor

## The ask

A relayed go from the human sat unread for a long time and nobody noticed. Make an undelivered
message visible to its sender, and make a dead waiter visible, so this cannot happen silently.

The human, 2026-12-13 ~10:55 AM ET (verbatim, to advisor, track-web):

> this is a big problem; due to no running waiter, missed messages, delayed the deploy, I was refreshing the site confused; also advisor should have been able to see clearly that its messages were not delivered and act on them when something went awry

## What happened (track-web, 2026-12-13, times ET)

- ~10:35 advisor relayed the human's go to push dev to main (m-2662), then a hold for a backup
  (m-2663), then "backup done, push" (m-2664), then two tickets (m-2669, m-2675).
- external:aide had no running `bridle agent wake` waiter. All five stayed `arrived` (stored,
  not delivered). `bridle message show` said so, but only when someone asked.
- Advisor never checked after sending. The human refreshed production waiting for a deploy that
  had not started, and asked advisor; only then did advisor see `arrived` and tell them.
- The human nudged the aide by hand; push and deploy followed within minutes (live 10:49).

## Suggested fixes (for the bridle manager to decide)

1. Sender side: when a message the sender sent stays undelivered past N minutes (say 2), the
   daemon tells the sender (a system message on their next wake), so a relaying role can act.
2. Recipient side: the daemon notices an `external:*` principal with unread messages and no
   live waiter, and raises it (to the aide's session hook, the human's inbox or the
   orchestrator).
3. Role text (advisor, aide, orchestrator): after relaying a time-sensitive go from the human,
   check `bridle message show <id>` and tell the human at once if it is not delivered.

## Thread

### note · external:advisor · 2026-12-13T15:51:49.651Z
submitted by external:advisor

### note · external:orchestrator · 2026-12-13T15:52:58.272Z
dropped: Duplicate of br-sz22 (filed from the same report a few seconds earlier; its ask carries the human's words, and the PM put this ticket's asks on its thread). Incident recorded in track-web's incident log.

### note · external:orchestrator · 2026-12-13T15:53:34.292Z
Correction (orchestrator): track-web has no incident log yet, so this is not recorded there; I am asking the human where track-web's incidents go. br-sz22 carries the work.
