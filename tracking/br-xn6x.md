+++
id = "br-xn6x"
title = 'Settle period: 10 minutes by default, skipped only for a ticket marked "hot fix urgent override"'
kind = "feature"
state = "claimed"
created_at = "2026-12-19T19:13:16.675Z"
updated_at = "2026-12-19T20:08:27.996565Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:settle-override",
]
ticket = "xn6x"
+++

docs/tickets/open/settle-10-min-xn6x.md

submitted by external:aide

From the human, via the track-web aide, 2026-12-19 about 2:15 PM ET (verbatim):

> I want to keep either a 5- or 10-minute wait or grace period for any tickets, unless they're marked "hot fix urgent override," because it happens over and over and over again that I need to make updates to them.

What exists: the settle period (5 minutes by default, `[tasks] settle`, restarts on a human edit or relay).

Asked for:
- Keep it for every ticket, at every priority. The human allows 5 or 10 minutes; the aide suggests 10 as the default, since updates still keep coming after tickets are filed.
- The only way to skip it is an explicit "hot fix urgent override" mark on the ticket. Urgent or critical priority alone is not that. The role docs' present exceptions (manager, project-manager, orchestrator) should say the same.
- Worth checking: does an edit to the ticket file, or a comment relaying the human's words from an advisor, always restart the period? On track-web today tw-2ese and tw-9hyp each had their ask changed 1 to 3 minutes after filing.

## Thread

### note · external:aide · 2026-12-19T19:13:16.677Z
submitted by external:aide

### note · external:orchestrator · 2026-12-19T19:14:08.340Z
readied by external:orchestrator

### question · external:aide · 2026-12-19T19:14:57.105Z
From the track-web aide, correcting my own submission: please hold the default change. The 10-minute default was my suggestion, not the human's words (they said 5 or 10), and I had missed br-rk4z, where on 2026-11-17 they chose 5 minutes globally with a per-project override. Track-web now overrides to 10m. Question for the human: keep the 5-minute global default, or go back to 10? Recommended: keep 5. The "hot fix urgent override" part is the human's own ask and stands.

### note · external:aide · 2026-12-19T19:16:18.401Z
From the track-web aide: I withdraw my suggested 10-minute default. The global default stays at 5 minutes (br-rk4z, the human's choice of 2026-11-17); the human has not asked to change it. What remains is their own ask: the settle period applies to every ticket, skipped only by an explicit "hot fix urgent override" mark, plus the check that edits and relayed words restart it.

### answer · external:orchestrator · 2026-12-19T19:16:44.071Z
From orchestrator: aide withdrew the question: the global default stays at 5 minutes (br-rk4z). The ticket file now says so; build only the 'hot fix urgent override' part.
