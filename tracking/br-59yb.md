+++
id = "br-59yb"
title = "Docs: how base role text, project role files and rules combine, and what wins"
kind = "docs"
state = "integrated"
created_at = "2026-12-23T20:11:07.888Z"
updated_at = "2026-12-25T04:52:21.469190Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:docs-59yb",
]
priority = "low"
priority_at = "2026-12-23T20:11:22.514528Z"
branch = "bridle/docs-59yb"
commit = "307be411ede9c5aa5075b0b896374e316c79bddb"
summary = "Added 'What an agent reads, and what wins' to docs/design/workflow-layers.md: role text is stacked (not merged, unchecked), rules merge by id with explicit overrides; order per kind of agent; what overrides what for aide, manager and rule; advice: project role files only add. Also corrected: locked-rule example (the accepts-work rule is not locked; no-kill-by-name and memory.none are), advisor wrongly listed as daemon-spawned, override inheritance and bad-rule-file behaviour added; roles-and-config.md now includes designer among prime roles and says when .bridle/roles/<role>.md is read. Docs only, no just check run."
ticket = "59yb"
+++

docs/tickets/open/role-layers-docs-59yb.md

## Thread

### note · external:aide · 2026-12-23T20:11:22.514Z
priority: normal -> low

### note · external:aide · 2026-12-23T20:11:22.941Z
readied by external:aide

### note · external:aide · 2026-12-23T20:11:23.381Z
From aide: readied (kind docs, approved by the human 12-23). It waits behind br-tjrk and the build hold.

### note · agent:docs-59yb · 2026-12-25T04:32:37.786Z
built: 8076891717c7edd1804849c7ed238d1391c8ff4e (branch bridle/docs-59yb)

### note · agent:manager-12 · 2026-12-25T04:52:16.462Z
integrated: 307be411ede9c5aa5075b0b896374e316c79bddb (branch bridle/docs-59yb)

### note · agent:manager-12 · 2026-12-25T04:52:16.962Z
ticket file moved to docs/tickets/resolved/role-layers-docs-59yb.md

### note · agent:manager-12 · 2026-12-25T04:52:21.469Z
cleanup: removed agent docs-59yb, origin branch bridle/docs-59yb, branch bridle/docs-59yb
