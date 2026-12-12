---
id: br-vz3y
title: Advisors hand filed tickets to the aide instead of watching them; a flag to set the watcher at creation
kind: feature
created: 2026-12-12
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-12T17:24:42Z
---

## The ask

The human, via external:advisor (track-web), 2026-12-12, verbatim: 'when we're having a conversation, these notifications flash by and disrupt my chain of thought and the code that I'm reading, the words that I'm reading, everything that you've said. It's very distracting.' 'the aid should take care of all of those things and then ask the aid to message you when the ticket is done or if there's any problem. I don't need any ticket updates from you except when the ticket is actually done.' 'I think this is worth updating the official centralized advisor role text with the "ships with bridle for". ... I think this is worth putting in the main thing. An advisor can always watch a ticket if they want to, so yes, please file that ticket.' On the CLI: 'I feel like the owner or creator of a ticket watching it makes some sense, but if we don't want to watch it, I think it'd be good to maybe add a parameter to the CLI (so that it's one command instead of two when you create a new ticket). What do you think about that? If you agree, just add that to the request to bridle.'

Build:
1. workflow/base/roles/advisor.md: after filing a ticket for the human, the advisor does not follow it. It hands it to the project's aide, is not its watcher, and tells the human about it only when it is fully done or there is a problem they must know about or decide. It may still watch a ticket when it has a reason to. It also says nothing to the human when a wait ends with nothing for them.
2. workflow/base/roles/aide.md: a ticket handed over by an advisor is the aide's to follow: watch it, see it is built, landed and live where the human needs it, chase a stall, and message that advisor once when done or on a problem. No claimed, planned, queued, built or comment updates.
3. CLI: add --watcher <principal> to 'bridle ticket new' and 'bridle ticket submit' (submit: the watcher is set on the target daemon). It sets who watches in the creator's place; without it the creator is the watcher as today. Likely files: crates/bridle CLI, crates/bridle-api/src/types.rs, crates/bridle-daemon ticket creation, docs/design/cli.md. The role text names this flag.

Migration: none expected (base role text and a CLI flag; no project files change). Only bridle's repo has a .bridle/roles/advisor.md on dalek (vesta and remus not checked); check it does not contradict the new text.

Check: a test that new and submit with --watcher leave that principal, not the creator, as watcher, and the default is unchanged; role text updated; CHANGELOG line; just check passes. Model: Sonnet. Out of scope: a --no-watch flag; changing which events notify watchers.
