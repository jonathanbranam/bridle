---
id: br-x6s4
title: Address mentions in comments, and one inbox for a visitor and a local session of the same name
kind: fix
created: 2026-12-23
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: [br-yrd3]
related: []
resolved: 2026-12-23T07:19:01Z
---

## The ask

Build the "Mentions and visitors" section of docs/design/agent-addressing.md (approved by the human 12/22; read "The rule" and that section, nothing else is needed).

1. A comment mention written as an at-sign followed by name@project mentions that address on that project. Today it silently mentions the same name on this project. The plain name@project with no leading at-sign mentions nobody, and the at-sign project:role form keeps working.
2. A visitor token waiting on project P and a local principal of the same name on P share one inbox: with both listening the local session gets the mail; with neither it waits, and whichever opens a waiter first receives it.

Build after br-yrd3 (the address parser). Files likely: the mention parser, wake.rs and the store in crates/bridle-daemon. Migration: none expected. Check: tests for the mention forms and for both and neither listening; CHANGELOG; just check. Model: Sonnet. Out of scope: anything in other sections of the page.
