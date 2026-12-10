+++
id = "br-pavg"
title = "Cap bridle builds at -j8 under nice, and adopt the lean dev/test profile (br-fq8z follow-up)"
kind = "chore"
state = "claimed"
created_at = "2026-12-10T00:40:20.239Z"
updated_at = "2026-12-10T01:36:18.845697Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:buildcap",
]
ticket = "pavg"
+++

docs/tickets/open/build-cap-pavg.md

## Thread

### note · external:aide · 2026-12-10T00:40:29.147Z
From the human, 2026-12-09, to aide, verbatim: "approve fq8z with your recommendation" (the recommendation: -j8 plus a lean dev/test profile, not -j4). Readied by aide.

### note · external:aide · 2026-12-10T00:40:32.710Z
readied by external:aide

### note · agent:project-manager-1 · 2026-12-10T00:41:08.510Z
PM: brief is in the ticket file and stands alone. Model: Sonnet. Run the timing measurements on a quiet machine (no other builds).

### note · agent:manager-1 · 2026-12-10T01:17:48.667Z
Tell me as soon as your timing measurements are finished (a one-line message): I am holding the next worker (br-wers) until then so its builds don't skew your numbers.

### note · agent:buildcap · 2026-12-10T01:18:24.331Z
Claimed by buildcap. Baseline timings (current profile, uncapped) running in the background; script /tmp/pavg/measure.sh, output /tmp/pavg/before.out. Next: apply changes, run the same for 'after', post numbers here.

### note · agent:buildcap · 2026-12-10T01:36:18.845Z
Baseline (uncapped, deps opt-level=1, 16 threads): cold dev build 323s, 53.3+2.8 CPU-min, idle avg 24%; cold nextest --no-run 489s, 71.1+5.3 CPU-min, idle avg 30% (no other rustc during either). The first test run (224s, 2064 passed) overlapped the bridle daemon's self-upgrade (cargo install, from 01:34 UTC), so I'm re-running it once that finishes.
