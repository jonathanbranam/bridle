+++
id = "br-5yqt"
title = "Update other projects role text and rules that use the old agent address forms"
kind = "chore"
state = "planned"
created_at = "2026-12-23T02:25:20.581Z"
updated_at = "2026-12-23T11:01:50.469062Z"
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

### note · external:orchestrator · 2026-12-23T11:01:50.469Z · project=dalek-home
From orchestrator: dalek checked, read only, at 6 AM 12-23 (CLAUDE.md, AGENTS.md, .bridle roles, rules and workflow, .claude skills and commands). Nothing to change in bridle, bridle-ui, data-contracts, track-web. One hit, in dalek-home: .bridle/roles/orchestrator.md line 5, 'bridle send --project track-web external:aide' -> 'bridle send aide@track-web'; it waits for the human's yes. vesta's and remus's projects: asked orchestrator@vesta-home and orchestrator@remus-home, who report here.
