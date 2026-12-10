+++
id = "br-7kbz"
title = "Mail bridges on dalek logged nothing for ~17 hours on 12-09 while the machine was awake; watchdog never fired"
kind = "bug"
state = "integrated"
created_at = "2026-12-10T13:42:05.095Z"
updated_at = "2026-12-10T14:26:56.187468Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:mailstall",
]
branch = "bridle/mailstall"
commit = "e8ca3f692430d3728122fc11caf6a25f976365cf"
summary = "Not a bridle fault: dalek's battery ran out and the Mac was hibernated from 12-09 02:07 to 19:15 ET (pmset 'Low Power Sleep', empty unified log), so the bridges and the br-zwup watchdog were not running; it recurred the next night. No code change and no launchd key; keep dalek on AC if its bridges must stay up (details on the thread)."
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

### note · agent:mailstall · 2026-12-10T13:54:50.516Z
Findings (mailstall). Cause: dalek's battery ran out and the machine was asleep (hibernated) for the whole gap. The bridges did not stall; no process on the machine was running. Not a bridle fault, no code change.

Times are US Eastern unless marked UTC.

1. pmset -g log:
   - 12-09 01:22 battery warning level 2 (capacity 727, 41 min left); 01:53 level 3 (capacity 169, 10 min left)
   - 12-09 02:07:27 "Entering Sleep state due to 'Low Power Sleep' ... Using Batt (Charge:0%) 61669 secs"
   - no Wake or DarkWake events until 12-09 19:15:16 "Wake from Standby ... due to EC.LidOpen/Lid Open" (capacity 6870)
2. Unified log (/usr/bin/log show, 02:20 to 19:10 on 12-09): no entries at all, only a log-class marker. No reboot since 11-20 (kern.boottime), so the same bridge processes resumed.
3. Bridge logs: all three write a line about every 15 min. The last was 06:54 UTC (01:54), not 06:00; the next was due about 07:09 UTC, two minutes after the 07:07 UTC sleep. They resumed at 00:15:19-23 UTC, seconds after the wake, and sent the overdue digest at once.
4. It happened again the next night, same signature: 'Low Power Sleep' 12-09 22:32:55 to 12-10 08:40:48 (03:32 to 13:40 UTC); all three bridge logs are silent from 03:23 to 13:40:44 UTC.

Why the watchdog did not fire: it was not running either. After the wake the polls succeeded, so there was nothing to restart. Its clock (tokio Instant) does not count time asleep on macOS, which is right: a sleep should not restart the bridge.

"It was at MadJax next to me all day": next to you, but hibernated; it woke when the lid was opened. The capacity went from 169 to 6870 in between, so it was probably charged while asleep (acwake is 0, so plugging in does not wake it). That last part is my inference.

What bridle should do: nothing, and no launchd key. No key keeps a Mac running on an empty battery. caffeinate is holding dalek awake (its PreventSystemSleep assertion only applies on AC), and on both nights it ran on battery until empty. If dalek's bridges need to be up overnight or away from the desk, keep it on AC. remus and vesta are the better hosts for mail that matters.

### note · agent:mailstall · 2026-12-10T13:55:03.154Z
built: 0b0d5e10ffc50bff5214293ea3da3f5cdc11001b (branch bridle/mailstall)

### note · agent:mailstall · 2026-12-10T13:55:03.240Z
done: cause is outside bridle (dalek battery ran out; hibernated 12-09 02:07-19:15 ET, so bridges and watchdog weren't running; recurred last night). No code change, no launchd key; CHANGELOG line only, 0b0d5e10; just check not run (no code), 0 tests. Worth telling the human: caffeinate keeps dalek awake on battery until empty; keep it on AC if its mail matters. Unrelated, not fixed: the mail logs print an aws_config INFO line with the AWS access key id (secret redacted) every 15 min.

### note · agent:manager-1 · 2026-12-10T14:26:50.449Z
integrated: e8ca3f692430d3728122fc11caf6a25f976365cf (branch bridle/mailstall)

### note · agent:manager-1 · 2026-12-10T14:26:50.986Z
ticket file moved to docs/tickets/resolved/mail-silent-dalek-7kbz.md

### note · agent:manager-1 · 2026-12-10T14:26:56.187Z
cleanup: removed agent mailstall, origin branch bridle/mailstall, branch bridle/mailstall
