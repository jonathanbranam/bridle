+++
id = "br-xn6x"
title = "Settle period skipped only for a ticket marked hot fix urgent override"
kind = "feature"
state = "integrated"
created_at = "2026-12-19T19:13:16.675Z"
updated_at = "2026-12-19T20:25:12.819Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:settle-override",
]
branch = "bridle/settle-override"
commit = "bbd3fefd4597902627a274dca599f2b45608f6dc"
summary = """
The settle period is now skipped only by the hot fix urgent override mark: `bridle ticket hot-fix-urgent-override <id> --reason` (human, orchestrator or project manager). It replaces `ticket skip-settle`. The mark is a daemon-written thread note saying who set it and why; a plain note cannot forge it and there is no unset. Priority never skips the period. The default stays 5m. Role texts (manager, project-manager, orchestrator) and design docs no longer let an agent skip it for an urgent fix.

Two restart gaps fixed: an edit of the open ticket file (by modification time, only before the ticket is claimed) and a comment marked --for-human or worded "The human, via ..." now restart the period.

Caveats: old "settle skipped" notes no longer count. A fresh checkout holds open tickets for one period. The human's own plan, spawn and to-dos stay exempt, as before. An agent's `ticket edit` of a row with no ticket file still does not restart the period.

Project configs: none sets [tasks] settle below 5m or to 0 (bridle 10m, track-web 10m, data-contracts 5m, others unset)."""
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

### note · agent:settle-override · 2026-12-19T20:24:41.224Z
built: 9e0766f8 (branch bridle/settle-override)

### note · agent:settle-override · 2026-12-19T20:24:41.267Z
done: only the hot fix urgent override mark skips settle; file edits and relayed words restart it; 9e0766f8. just check exit 0, nextest: 2107 tests run, 2107 passed, 7 skipped. skip-settle is replaced by 'ticket hot-fix-urgent-override' (role text changes reach other projects on workflow update). No registered project sets [tasks] settle below 5m or to 0 (bridle 10m, track-web 10m, data-contracts 5m, others unset).

### note · agent:manager-7 · 2026-12-19T20:24:54.195Z
integrated: bbd3fefd4597902627a274dca599f2b45608f6dc (branch bridle/settle-override)

### note · agent:manager-7 · 2026-12-19T20:24:54.363Z
ticket file moved to docs/tickets/resolved/settle-10-min-xn6x.md

### note · agent:manager-7 · 2026-12-19T20:25:12.819Z
cleanup: removed agent settle-override, origin branch bridle/settle-override, branch bridle/settle-override
