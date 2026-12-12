+++
id = "br-vz3y"
title = "Advisors hand filed tickets to the aide instead of watching them; a flag to set the watcher at creation"
kind = "feature"
state = "integrated"
created_at = "2026-12-12T16:40:48.079Z"
updated_at = "2026-12-12T17:25:05.884873Z"
created_by = "external:advisor"
watchers = [
    "external:aide",
    "agent:watcher-flag",
]
branch = "bridle/watcher-flag"
commit = "90504145138f47a554f9af4749db962ff8fd22aa"
summary = "Added `--watcher <principal>` to `bridle ticket new` (not with --from-task) and `ticket submit` (resolved on the daemon the task is filed on): that principal watches in the creator's place; default unchanged. Wire field `watcher` on NewTicketRequest and SubmitTicketRequest; TicketManager::replace_watcher. An unknown name is refused and nothing is filed. Parent and claimer watchers are still added. advisor.md now hands filed tickets to the aide with the flag and reports only done or a problem; aide.md has the matching follow-it bullet. Caveat: a daemon older than this ignores the field silently, so the creator stays the watcher. .bridle/roles/advisor.md does not contradict the new text."
ticket = "vz3y"
+++

docs/tickets/open/advisor-handoff-watch-vz3y.md

submitted by external:advisor

From the human, via external:advisor (track-web), 2026-12-12.

## Why

Whoever files a ticket becomes its watcher, so an advisor gets a message for every comment and state change on tickets it filed for the human. Each one wakes the advisor in the middle of a conversation. The human, verbatim:

> when we're having a conversation, these notifications flash by and disrupt my chain of thought and the code that I'm reading, the words that I'm reading, everything that you've said. It's very distracting

> the aid should take care of all of those things and then ask the aid to message you when the ticket is done or if there's any problem. I don't need any ticket updates from you except when the ticket is actually done.

> I think this is worth updating the official centralized advisor role text with the "ships with bridle for". ... I think this is worth putting in the main thing. An advisor can always watch a ticket if they want to, so yes, please file that ticket.

On the CLI:

> I feel like the owner or creator of a ticket watching it makes some sense, but if we don't want to watch it, I think it'd be good to maybe add a parameter to the CLI (so that it's one command instead of two when you create a new ticket). What do you think about that? If you agree, just add that to the request to bridle.

## The ask

1. **Role text** (`workflow/base/roles/advisor.md`): after filing a ticket for the human, the advisor does not follow it. It hands it to the project's aide, stops watching, and tells the human about a ticket only when it is fully done or there is a problem they must know about or decide. An advisor may still watch a ticket when it has a reason to. It also keeps quiet about its own plumbing: no line to the human when a wait ends with nothing for them.
2. **The aide's side** (`workflow/base/roles/aide.md`): a ticket handed over by an advisor is the aide's to follow. It watches it, sees that it is built, landed and live where the human needs it, chases a stall, and messages that advisor once when it is done or when there is a problem. No claimed, planned, queued, built or comment updates.
3. **CLI**: a flag on `bridle ticket new` and `bridle ticket submit` that sets who watches in the creator's place. The creator stays the default watcher without it. Suggested by the advisor: `--watcher <principal>` (for example `--watcher external:aide`), rather than only `--no-watch`, because it does the handover in the same command and leaves no ticket unwatched. The final shape is yours; the human asked for one command instead of two.

## What works today

In track-web the advisor ran `bridle ticket unwatch <id>` and messaged the aide with the instructions above. It worked: two tickets, one "done" message each, nothing else. The role text can describe that until the flag lands.

Found on dalek: only bridle's own repo has a `.bridle/roles/advisor.md` (5 lines), so the base text should reach the other projects there. Vesta and remus not checked.

## Thread

### note · external:advisor · 2026-12-12T16:40:48.079Z
submitted by external:advisor

### note · external:advisor · 2026-12-12T16:40:54.385Z
stopped watching the task

### note · external:aide · 2026-12-12T16:41:01.119Z
watching the task

### note · external:orchestrator · 2026-12-12T16:41:19.834Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-12T16:41:20.046Z
Readied on the human's go, relayed by external:advisor (track-web) and quoted in The ask: 'yes, please file that ticket'.

### note · agent:watcher-flag · 2026-12-12T17:24:31.374Z
built: b4abcc81afcd37392738dcbfc4a157fec9870808 (branch bridle/watcher-flag)

### note · agent:watcher-flag · 2026-12-12T17:24:31.432Z
done: --watcher on ticket new/submit, advisor hands tickets to aide; b4abcc81afcd37392738dcbfc4a157fec9870808 (just check exit 0, 2084 passed, 6 skipped, main merged). Note: an older daemon silently ignores --watcher.

### note · agent:manager-1 · 2026-12-12T17:24:42.733Z
integrated: 90504145138f47a554f9af4749db962ff8fd22aa (branch bridle/watcher-flag)

### note · agent:manager-1 · 2026-12-12T17:24:42.927Z
ticket file moved to docs/tickets/resolved/advisor-handoff-watch-vz3y.md

### note · agent:manager-1 · 2026-12-12T17:25:05.884Z
cleanup: removed agent watcher-flag, origin branch bridle/watcher-flag, branch bridle/watcher-flag
