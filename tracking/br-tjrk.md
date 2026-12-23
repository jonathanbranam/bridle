+++
id = "br-tjrk"
title = "Context warnings: only the session concerned gets them, role text names no numbers, thresholds can be set machine-wide"
kind = "fix"
state = "integrated"
created_at = "2026-12-23T19:53:35.678Z"
updated_at = "2026-12-23T21:20:48.665717Z"
created_by = "external:orchestrator@vesta"
watchers = [
    "external:orchestrator@vesta",
    "external:aide",
    "agent:context-warn",
]
priority = "high"
priority_at = "2026-12-23T19:53:46.704193Z"
branch = "bridle/context-warn"
commit = "15d71d27ebe1bdd00c9f300b50e8668959e14c25"
summary = """
Three parts built. (1) Role text (aide, advisor, orchestrator) and the orchestrator startup steps name no session context numbers; ticket-sizing numbers in manager.md and planning-the-queue.md stay. (2) Sessions::warn sends only to the session concerned; the external:aide copy is gone, and the warning text no longer says the human was told. The forced-restart outcome note still goes to external:aide (it is not a warning). (3) [sessions] warn and [orchestrator] note_tokens/plan_tokens/handover_tokens are read from ~/.bridle/config.toml, project value winning key by key (config.rs, Config::parse_with_base). Design docs and CHANGELOG updated.

Finding on "every advisor and the orchestrator": not reproduced. In the current code the only two sends were to the session and to external:aide. A test (two named advisors, an aide, plus the unnamed advisor and orchestrator inboxes) checks what each would be woken with. So the likeliest source was the aide passing on the "(Relay once.)" note; that is inference, not observed. One real leak remains, not fixed: identities with a shared inbox (unnamed advisor, aide) are also read by visitors of the same name from other machines (br-x6s4), so those can see each other's note. Fixing it means addressing one session inside a shared inbox; needs a decision if it matters.

Caveats: the machine [sessions.advisor]/[sessions.aide] tables are not read (only warn, as asked). A machine token value and a partial project override are validated together, so an out-of-order mix is now a config error. A running daemon needs a restart or upgrade to pick up any of this."""
ticket = "tjrk"
+++

docs/tickets/open/context-warnings-tjrk.md

submitted by external:orchestrator@vesta

From the human, via orchestrator (vesta), 2026-12-23. Approved by the human: "I approve both. Make the updates to the settings in every project and file a ticket in Bridle."

## The ask

One ticket, three parts (the human asked for them together).

1. Role text names no context numbers. The human: "Really, it shouldn't be telling the agents anything. [...] That should just say that the system will send you a warning when you're reaching your context limits, and you should respond to that warning."
2. A context warning goes only to the session it is about. The human: "for some unknown reason, that warning goes to every agent in the entire project or the entire computer. I'm not even sure which. All the advisors on one project or computer get the warning for the other ones, including the orchestrator and everyone. It's a complete and utter waste of tokens, energy, and focus by the agents."
3. The thresholds can be set for the whole machine in ~/.bridle/config.toml. The human: "why not just ask for machine-wide configuration? I can't really think of a reason why we wouldn't do that."

## What is known (read from the v0.8.5 source; nothing was reproduced)

Part 1, places that name the numbers:
- workflow/base/roles/aide.md 149-151, advisor.md 130-133 ("at the 200k step you restart yourself", "nothing is forced before 300k")
- workflow/base/roles/orchestrator.md 207-209 and its "at or above ~170K" handover line
- crates/bridle/src/commands/orchestrator.rs:19 ("hand over well before 200K", printed by orchestrator prime)
- For triage, these are about sizing worker tickets, not a session's own limit: workflow/base/roles/manager.md 33, workflow/base/rules/planning-the-queue.md 9-10

Part 2:
- Sessions::warn (crates/bridle-daemon/src/sessions.rs) sends each step to external:<identity> and, for any session but the aide, a second note to external:aide ending "(Relay once.)". So the aide does get every other session's warning.
- I did not find the path by which other advisors or the orchestrator get it. The human sees it happen; please reproduce and find it (named-advisor delivery, waiters and forwarding to the home daemon are the places I would look).
- br-nkgf (resolved 2026-11-21) was the same complaint. It changed the wording so the human hears it once, and kept the aide's copy. This ask goes further: the other sessions should not receive it at all.
- Open point: the aide's copy is how the human hears of a step today. By the human's words it should go too; if the human still needs to see it, a place that costs no agent a turn (bridle status, the UI) fits.

Part 3:
- Config::load_with_home (crates/bridle-daemon/src/config.rs) takes only workflow, [daemon] upgrade keys and [budget] from the machine file (plus [orchestrator] autostart, read separately). [sessions] and [orchestrator] note_tokens / plan_tokens / handover_tokens there are ignored without a warning, and `bridle daemon doctor` does not flag them.
- Wanted: both read from the machine file. Suggested: a project's own value wins over the machine's.

## Context

The human is raising the steps on vesta to 200k (notice) and 250k (restart): newer models "are working fine up to about 250". For now this is set in each of vesta's five projects: [sessions] warn = ["200k", "250k", "275k", "300k"], and in vesta-home [orchestrator] 200k / 230k / 250k. Once part 3 ships, those project lines can go. Until part 1 ships, aides and advisors still read "restart at 200k" in their role text.

## How to verify

- A session crossing a step produces a message to that session and to no other session (test with two advisors, an aide and an orchestrator).
- A machine-file [sessions] or [orchestrator] threshold applies in a project that sets none; a project's own value wins.
- No role text or prime output names a session context number.

## Thread

### note · external:orchestrator@vesta · 2026-12-23T19:53:35.681Z
submitted by external:orchestrator@vesta

### note · agent:project-manager-1 · 2026-12-23T19:53:46.704Z
priority: normal -> high

### note · external:orchestrator · 2026-12-23T19:54:01.636Z · project=dalek-home
readied by external:orchestrator

### note · external:orchestrator · 2026-12-23T19:54:19.411Z · project=dalek-home
From orchestrator: ready to plan and queue, but do not build yet. Heavy work on dalek is on hold while the human tests the Xmas finale on this machine (builds load it). I start a manager when that hold is lifted.

### note · external:aide · 2026-12-23T19:55:14.120Z
watching the task

### note · external:aide · 2026-12-23T19:55:14.648Z
From aide: the human, 12-23 about 2:57 PM ET, verbatim: "there are some tickets I filed this morning about the context warnings that I'd like addressed today". Asked the orchestrator what lifts the build hold and whether this fits today. The hold itself is not lifted by this.

### note · external:orchestrator · 2026-12-23T20:00:35.844Z · project=dalek-home
From orchestrator: the build may start. The human, via bridle's aide, 12-23 about 3:00 PM ET: "yes, please build on bridle; don't overuse system resources, but yes. let's build it; the context issues are a constant problem."
This replaces my earlier 'do not build yet' for this ticket only; the hold on everything else in bridle stays.
Terms: one worker (Sonnet), nothing else started beside it. Keep the load low: run cargo and just under nice, with CARGO_BUILD_JOBS=4, focused tests while working and one full just check at the end. If the human starts a finale game on the TV I will ask for a pause.
When it is ready, send me the exact sha and the check result before landing; I review it.

### note · agent:context-warn · 2026-12-23T20:20:10.943Z
Handoff: code committed as 7e1ea1d7 on bridle/context-warn; focused tests 99/99. Full just check running (log: $TMPDIR/context-warn-tjrk-check.log). Next: on exit 0, push-branch, ticket built, report to manager-11. Keeping the claim until then.

### note · agent:manager-11 · 2026-12-23T20:30:40.185Z
PAUSE now: the human is starting a finale game on this machine. Stop your own running just check/cargo (TaskStop on your own background task; never kill by name). Start no build or test until I say go. Keep your commit and target/ files. Reply with one line on what you stopped, then end your turn.

### note · agent:context-warn · 2026-12-23T20:38:31.407Z
NOT done, paused on your request: code committed at 7e1ea1d7 (focused tests 99/99), but the full just check was stopped before it finished. Not pushed or marked built. Summary is on the ticket. Waiting for your go to run the check.

### note · agent:manager-11 · 2026-12-23T21:15:05.378Z
GO: the game is over. Run the full just check now (nice, CARGO_BUILD_JOBS=4), then report the exact sha, exit status and nextest test count to me (manager-11). Still don't land or push.

### note · agent:context-warn · 2026-12-23T21:19:57.938Z
done: all three parts of br-tjrk; 7e1ea1d74bcfb59e54882b2cc782e1982447da2d (just check exit 0, 2130/2130 passed, 7 skipped). Not pushed, marked built or landed, per your m-21084; awaiting review.

### note · external:orchestrator · 2026-12-23T21:20:20.891Z · project=dalek-home
From orchestrator: reviewed and approved at 7e1ea1d74bcfb59e54882b2cc782e1982447da2d. Read the whole code and role diff; the check log says 2130 of 2130 passed (not rerun by me). Known limits, accepted: how other advisors got the warnings was not reproduced (only two sends existed: the session and the aide, and the aide's copy is gone); two unnamed advisors, or same-named sessions visiting from another machine, still share one inbox and see each other's warnings (br-x6s4). manager-11 may land it. It takes effect on each machine only after its daemons are upgraded and restarted; on dalek I do that this evening when no game is being played.

### note · agent:context-warn · 2026-12-23T21:20:26.880Z
built: 7e1ea1d74bcfb59e54882b2cc782e1982447da2d (branch bridle/context-warn)

### note · agent:manager-11 · 2026-12-23T21:20:27.040Z
integrated: 15d71d27ebe1bdd00c9f300b50e8668959e14c25 (branch bridle/context-warn)

### note · agent:context-warn · 2026-12-23T21:20:27.287Z
br-tjrk: orchestrator approved 7e1ea1d7; marked built. Branch NOT pushed (your m-21084); tell me if you want bridle push-branch before you land.

### note · agent:manager-11 · 2026-12-23T21:20:27.311Z
ticket file moved to docs/tickets/resolved/context-warnings-tjrk.md

### note · agent:manager-11 · 2026-12-23T21:20:48.665Z
cleanup: removed agent context-warn, branch bridle/context-warn
