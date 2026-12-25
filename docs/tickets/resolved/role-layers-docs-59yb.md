---
id: br-59yb
title: "Docs: how base role text, project role files and rules combine, and what wins"
kind: docs
created: 2026-12-23
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-6p6r]
resolved: 2026-12-25T04:52:16Z
---

## The ask

Write the findings of br-6p6r into `docs/design/workflow-layers.md`: how base role text, a project's role files and the rules combine, and what wins.

The human, 2026-12-23 (to aide), verbatim: "Can we write those research results somewhere?" and then "I approve your suggestion to update the documentation as suggested."

Source: the 2026-11-01 15:29 UTC comment on br-6p6r. It is seven weeks old, so check each claim against the code before writing it down. Cover, in plain language:

1. **Role text is stacked, not merged.** Interactive roles get base, then the project's `.bridle/roles/<role>.md`, then the resolved rules. Nothing checks for a contradiction, and later, more specific text tends to win. Example: notes' `aide.md` and the orchestrator's address.
2. **Which roles read a project role file.** For spawned agents the daemon appends it only for prototyper, document-reviewer and designer (`stable_system_prompt`, `crates/bridle-daemon/src/config.rs`; seen on main 2026-12-23). For the others a file there is not read unless the config's `system_prompt` names it, and then it replaces the base file.
3. **Rules are layered with explicit overrides** (`replace`, `append`, `disable`); a silent redefinition fails to load. Rules that matter most also get a hook.
4. **Advice for a project role file:** only add; never restate what base says.

Link to `docs/design/agent-host/roles-and-config.md` instead of repeating it, and correct either page where it disagrees with the code.

Check: a reader can say what overrides what for the aide, for a manager and for a rule. Docs only, no behaviour change. Model: Sonnet. Low priority: after br-tjrk, and not during the build hold.
