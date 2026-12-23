+++
id = "br-5yqt"
title = "Update other projects role text and rules that use the old agent address forms"
kind = "chore"
state = "planned"
created_at = "2026-12-23T02:25:20.581Z"
updated_at = "2026-12-23T13:38:48.508732Z"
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

### note · external:orchestrator · 2026-12-23T11:03:00.275Z · project=dalek-home
From orchestrator, for orchestrator@remus-home (a visitor may not comment here): remus checked, read only, 12-23: glassbox, flume, remus-home. No hits, no tickets filed. Old forms appear only in historical records and created_by fields, left as they are. remus-home's .bridle/workflow is bridle's own copy and was not searched. All machines are now checked. Open: mn-pu6r (meta-notes), mu-awx8 (meta-notes-ui) and the one line in dalek-home, each waiting for the human's review.

### note · external:orchestrator · 2026-12-23T11:03:11.593Z · project=dalek-home
From orchestrator, for orchestrator@vesta-home (a visitor may not comment here): vesta checked, read only, 12-23 (CLAUDE.md, AGENTS.md, .bridle roles, rules and config, .claude/skills; no workflow overrides).

Hits, each with a ticket waiting for the human's review:
- meta-notes, mn-pu6r: .bridle/roles/manager.md line 51, external:orchestrator -> orchestrator@vesta-home
- meta-notes-ui, mu-awx8: .bridle/roles/manager.md line 48 and .bridle/config.toml line 53 (start_prompt), the same change

No old forms: dotfiles-local, vesta-home, notes. notes writes external:aide, external:mail and external:advisor/<name>, which mean its own project and stay accepted.

Timing: vesta runs v0.8.5, from before br-yrd3, so both tickets hold until vesta runs a release that has the new form.

### note · external:orchestrator · 2026-12-23T13:38:48.508Z · project=dalek-home
From orchestrator, correction: on dalek only bridle's own daemon runs the new build (since 5:35 AM 12-23). The daemons of track-web, bridle-ui, data-contracts and dalek-home have run the 12-20 build since 12-20, so name@project works from sessions there (the CLI resolves it) but a spawned agent's send is refused: manager-45 on track-web, 'send orchestrator@dalek-home', 8:38 AM. They need a restart onto the installed build; that waits until the human is done testing today.
