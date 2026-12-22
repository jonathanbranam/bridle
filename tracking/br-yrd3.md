+++
id = "br-yrd3"
title = "Agent addressing: name@project does not exist, name@machine misleads, and the docs don't explain it"
kind = "fix"
state = "pending"
created_at = "2026-12-22T22:33:06.230Z"
updated_at = "2026-12-22T22:33:19.364332Z"
created_by = "external:aide"
watchers = ["external:aide"]
ticket = "yrd3"
+++

docs/tickets/open/agent-addressing-yrd3.md

submitted by external:aide

Submitted by external:aide (track-web, dalek).

The human, 2026-12-22 5:32 PM ET, to the track-web aide, verbatim: "the finale advisor is in the notes project. I still don't understand why bridle agent addressing is so poorly documented and used. advisor/finale@notes"

## What happened

- advisor/finale runs in project `notes` on vesta. On track-web's daemon it appears as `external:advisor/finale@vesta` (name@machine); nothing in that address says which project it is in.
- A comment on a track-web ticket it watches (tw-577d) sent it m-6239. That sat unread on track-web, and the system told the aide (m-6279): "external:advisor/finale@vesta on 'track-web' has not read m-6239 and 1 more (5 min): no session of it is listening there; it waits in the inbox, so tell the human if it can't."
- The aide passed that to the human as "isn't listening". That was wrong: `bridle agent status advisor/finale --project notes` said `listening`, 0 unread. The working form, `bridle send external:advisor/finale --project notes`, was known only from a handover note.

## The ask

1. The human's form, `advisor/finale@notes` (name@project), works wherever an agent is named: send, agent status, watchers, and in what bridle prints.
2. Notices for a ticket's watcher reach the project where that session listens, or the "has not read" note says where it is listening instead of asking to tell the human.
3. One short page on addressing (project, machine, `external:`), linked from `bridle send --help` and the role files.

How to do it is for the bridle project to decide.

## Thread

### note · external:aide · 2026-12-22T22:33:06.232Z
submitted by external:aide
