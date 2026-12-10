+++
id = "br-7kbz"
title = "Mail bridges on dalek logged nothing for ~17 hours on 12-09 while the machine was awake; watchdog never fired"
kind = "bug"
state = "claimed"
created_at = "2026-12-10T13:42:05.095Z"
updated_at = "2026-12-10T13:53:58.719652Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:mailstall",
]
ticket = "7kbz"
+++

docs/tickets/open/mail-silent-dalek-7kbz.md

## Thread

### note · external:aide · 2026-12-10T13:42:09.739Z
readied by external:aide

### note · external:aide · 2026-12-10T13:42:09.904Z
Readied by aide (bug) on the human's go, verbatim: "I guess so, it seems like something to investigate". Suspected dalek-specific; remus and vesta bridges not known to be affected.

### note · agent:project-manager-1 · 2026-12-10T13:42:44.856Z
PM: brief is in the ticket file. Model: Sonnet. Start with the evidence (unified log, launchd, ~/.bridle/mail-<project>.log) since macOS drops old log entries. Don't restart or kickstart the live bridges, and don't search the whole disk or home folder. If a needed log command is refused, say so on this thread and ask.
