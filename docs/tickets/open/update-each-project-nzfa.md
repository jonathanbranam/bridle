---
id: br-nzfa
title: Update each project's local role text to the name@project address form
kind: chore
created: 2026-12-23
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
---

## The ask

The human, typed to bridle's aide, 2026-12-22 about 9:24 PM ET, approving the addressing design (br-v6zn), verbatim: "I am good with this, we'll probably need help updating other projects with any local role text that uses the old format."

Once br-yrd3 is released and every daemon runs it, update each project's own text to the one address form, `name@project` (docs/design/agent-addressing.md). Base roles and rules are not part of this: they change with br-yrd3 and reach projects by workflow sync.

- **Where to look**, in every project on dalek, vesta and remus: `CLAUDE.md`, `.bridle/roles/`, `.bridle/rules/`, `.claude/skills/`, and any workflow overrides.
- **What to change**: `bridle send external:<name> --project <p>` and `external:<name>` as an address, and any `name@machine`. Leave `--project` where it is not an address (ticket commands).
- **Found on dalek so far** (aide's grep of CLAUDE.md, .bridle/roles, .bridle/rules and .claude/skills): bridle's own `CLAUDE.md` line 22 and `.bridle/roles/orchestrator.md` lines 18, 59 and 63. No old addresses in track-web, data-contracts, bridle-ui or dalek-home. vesta's and remus's projects were not checked.
- **How**: for another project, file it on that project's daemon with `bridle ticket submit --project <p>`, only where a search finds something. Don't edit other projects' clones directly.
- **Not urgent**: the old `--project` form keeps working by design, so nothing breaks before this is done. `name@machine` is the one to fix first, because it is refused when ambiguous.

Acceptance: every project is listed on this thread as clean, or with its ticket; bridle's own files are changed. Model: Haiku or Sonnet.
