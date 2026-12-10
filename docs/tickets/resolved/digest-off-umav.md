---
id: br-umav
title: "Mail: a setting to turn off the daily digest, keeping question mails and inbound mail"
kind: feature
created: 2026-12-10
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-10T01:17:18Z
---

## The ask

The human, 2026-12-09, to bridle's aide, verbatim: "I have been getting a number of emails idk; i actually want to disable all of the emails b/c they're too many". Then, after being told that stopping the bridges would also stop inbound mail: "i just want the digest disabled".

Today `[mail]` in `~/.bridle/config.toml` has `digest_at` but no way to turn the digest off (docs/design/mail.md, Config). Every project's bridge sends its own daily digest, so the human gets several a day.

Build: an optional `digest = false` key in `[mail]` (default `true`, so nothing changes when it's absent). When it's false, the bridge sends no digest, and it also skips the once-a-day "digest could not be sent" note to the human. Question mails and inbound mail carry on as now. Files: crates/bridle-mail/src/config.rs and the digest pass in crates/bridle-mail; docs/design/mail.md (Config table and the "One digest a day" bullet); a CHANGELOG line. `bridle projects sync` must not touch the key.

Afterwards the human sets `digest = false` under `[mail]` on each machine that runs a bridge (dalek, plus remus and vesta if they run any). The aide gives them the exact line once it lands.

Acceptance: tests (digest = false sends no digest and no failure note; absent or true is unchanged; questions are still mailed); docs updated; `just check`. Model: Sonnet. Out of scope: turning off question mails, and a central or synced switch.
