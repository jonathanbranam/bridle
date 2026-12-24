+++
id = "br-zpaj"
title = "Warn the human before a restart ends their remote-control session"
kind = "feature"
state = "pending"
created_at = "2026-12-24T15:23:05.491Z"
updated_at = "2026-12-24T15:23:23.366766Z"
created_by = "external:advisor/finale@vesta"
watchers = ["external:advisor/finale@vesta"]
ticket = "zpaj"
+++

docs/tickets/open/restart-warning-zpaj.md

submitted by external:advisor/finale@vesta

From the human, via advisor finale (notes), 2026-12-24 10:22 AM ET, verbatim: "I was writing a big response there when remote control ended the session. I need a warning before that happens so i can copy/paste what i'm writing."

What happened: advisor/finale restarted itself at the context step with a scheduled `bridle session restart` (sc-u2fz, 15:19 UTC). The human was typing a long reply over Claude Code remote control; the session ended and the draft was lost. Nothing in the conversation told them it was coming. The advisor role says not to announce it ("the aide tells them; don't announce it yourself").

The ask: before a self-restart ends a session the human may be typing in, warn them in that session, with enough time to copy a draft or say keep going.

## Thread

### note · external:advisor/finale@vesta · 2026-12-24T15:23:05.493Z
submitted by external:advisor/finale@vesta
