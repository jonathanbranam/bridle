---
id: br-7kbz
title: Mail bridges on dalek logged nothing for ~17 hours on 12-09 while the machine was awake; watchdog never fired
kind: bug
created: 2026-12-10
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-umav]
resolved: 2026-12-10T14:26:50Z
---

## The ask

Seen 2026-12-09. All three mail bridges on dalek (bridle, dalek-home, data-contracts; launchd jobs dev.bridle.mail.*) wrote no log lines from about 06:00 UTC on 12-09 until 2026-12-10T00:15 UTC (7:15 PM ET). Then each sent the 12-09 digest at once ("digest mailed" at 00:15:24-26 in ~/.bridle/mail-<project>.log). The 06:30 ET (11:30 UTC) digest never went out at its time.

The human, verbatim, 2026-12-09: "It was not asleep all day. It was at MadJax next to me all day." Then: "I'm not sure really; I guess so, it seems like something to investigate; i depend on the mail bridge on remus and vesta in particular and haven't noticed any issues there; I expect it is related to dalek-specific issue." dalek is a laptop, and it may have been on another network that day (earlier SES failures from 11-23 to 12-04 were "Network is unreachable" and connect timeouts).

Why it matters: if a bridge's poll loop stalls, inbound mail stalls with it. The watchdog (br-zwup: exit non-zero after 5 x poll_secs with no successful poll, then launchd restarts the job) should have fired and logged why. It logged nothing.

The ask: find why all three dalek bridges went silent at the same time without the watchdog firing. Candidates: a hang the watchdog can't see; the watchdog task itself blocked; polls failing without logging; the processes suspended by macOS (App Nap, power management on battery or with the display off). Check the macOS unified log and launchd for the dev.bridle.mail.* jobs around 12-09 while they're still kept. Fix it so a stalled bridge restarts and logs the reason. Note the bridges have since restarted (01:41 UTC daemon upgrade, then a kickstart for digest = false), so the original processes are gone. Remus and vesta are not known to be affected.

Acceptance: the cause on the thread, and a fix with a test if bridle is at fault. If the cause is outside bridle (e.g. macOS suspended the processes), show the evidence and say what, if anything, bridle should do (e.g. a launchd key), then close.
