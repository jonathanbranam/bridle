---
id: br-kf36
title: bridle doctor warns when a project role file is never read, replaces base, or names an unknown address
kind: feature
created: 2026-12-23
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-6p6r]
---

## The ask

`bridle doctor` warns about a project role file that does not do what its author expects.

From br-6p6r (research, resolved 2026-12-23). The aide proposed filing this at low priority together with the docs ticket and resolving br-6p6r. The human, 2026-12-23, verbatim: "Sure, I approve that resolution to the research ticket. I think the main thing is that, ideally, the future of this system is Flume, although there are still a lot of gaps between what Flume can do (and is targeted to do long term) and what Bridle can do. [...] I think Flume is doing a better job at these roles currently, the role map system. I don't know. Long term, these two systems should come together somehow, but that's not the concern now."

So keep this small: a check, not a redesign of roles.

Warn, for each file in `.bridle/roles/`, when:

1. **It is never read**: the role does not append a project file and no config `system_prompt` names it. For spawned agents only prototyper, document-reviewer and designer append one (`stable_system_prompt`, `crates/bridle-daemon/src/config.rs`).
2. **It replaces the base role file**: a config `system_prompt` points at it, so the agent does not get bridle's text for that role.
3. **It names an address that does not exist**: not a recipient or a `name@project` in the registry (`docs/design/agent-addressing.md`).

Warnings only: nothing is refused or rewritten. Known cases to look at: the `manager.md` files in meta-notes and meta-notes-ui on vesta; which of 1 or 2 applies there has not been checked.

Check: a test for each warning, and none for a project without role files or with a plain appended one; `just check`; CHANGELOG; docs. Migration: none, it only reports. Out of scope: detecting contradictions in prose, editing any project's files, anything in Flume. Model: Sonnet.
