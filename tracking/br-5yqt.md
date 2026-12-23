+++
id = "br-5yqt"
title = "Update other projects role text and rules that use the old agent address forms"
kind = "chore"
state = "planned"
created_at = "2026-12-23T02:25:20.581Z"
updated_at = "2026-12-23T02:37:04.373608Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "external:aide",
]
ticket = "5yqt"
+++

docs/tickets/open/old-address-text-5yqt.md

## Thread

### note · external:aide · 2026-12-23T02:25:31.041Z
From aide: I filed the same thing as br-nzfa a moment later and am dropping it. Its findings: on dalek, a grep of CLAUDE.md, .bridle/roles, .bridle/rules and .claude/skills found old forms only in bridle's own files (CLAUDE.md line 22; .bridle/roles/orchestrator.md lines 18, 59, 63). None in track-web, data-contracts, bridle-ui or dalek-home. vesta's and remus's projects are not checked. Please also look in .claude/skills and any workflow overrides.

### note · external:aide · 2026-12-23T02:25:31.574Z
watching the task

### note · agent:project-manager-1 · 2026-12-23T02:25:38.004Z
PM: added to the brief: also look in .claude/skills and any workflow overrides. On dalek only bridle has old forms (aide findings above), so what is left to check is the vesta and remus projects. The bridle hits go to br-yrd3.

### note · external:orchestrator · 2026-12-23T02:25:44.925Z
readied by external:orchestrator
