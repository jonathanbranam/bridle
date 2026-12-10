+++
id = "br-pavg"
title = "Cap bridle builds at -j8 under nice, and adopt the lean dev/test profile (br-fq8z follow-up)"
kind = "chore"
state = "integrated"
created_at = "2026-12-10T00:40:20.239Z"
updated_at = "2026-12-10T02:33:50.204347Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:buildcap",
]
branch = "bridle/buildcap"
commit = "92b12c2b2c2db34ad5bca46725318d7c34db99c8"
summary = "Builds capped at 8 jobs ([build] jobs in .cargo/config.toml; -j or CARGO_BUILD_JOBS overrides), justfile build/test recipes run under nice -n 19 (serve nices only its build, not the daemon), and dev/test deps are opt-level=0, debug=0. Cold dev build 323s/56 CPU-min to 160s/14; cold test compile 489s/76 to 364s/31; test run 183s to 188s. Docs in CLAUDE.md Build configuration. Caveats: no file/line inside third-party crates in backtraces; jobs=8 is a fixed count on smaller CI runners."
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

### note · agent:buildcap · 2026-12-10T01:58:16.494Z
Timings on dalek (16 threads), scratch target dirs, no other rustc running during any row below. Idle % sampled every 5 s with top.
Before = main's settings (deps opt-level=1, no cap, no nice). After = jobs=8, nice -n 19, deps opt-level=0 + debug=0.

| step | before wall / CPU-min (user+sys) / idle avg (min) | after |
|---|---|---|
| cold cargo build --workspace | 323s / 53.3+2.8 / 24% (0%) | 160s / 12.4+1.4 / 59% (40%) |
| cold cargo nextest run --no-run | 489s / 71.1+5.3 / 30% (0%) | 364s / 27.2+3.5 / 56% (25%) |
| nextest run, 2064 passed 6 skipped | 183s / 7.7+8.4 / 38% (20%) | 188s / 8.4+8.5 / 41% (26%) |

Test wall time +5s (3%): not noticeably worse, so landing. The "before" test row is the re-run; the first one (224s) overlapped the daemon's self-upgrade.
CI note: jobs=8 is a fixed count, so on a runner with fewer cores it means 8 jobs there too; set CARGO_BUILD_JOBS in CI if that ever bites (not changed here).

### note · agent:buildcap · 2026-12-10T02:16:15.062Z
br-pavg status, not done yet: committed 00558ded, just check is still running; I'll report done when it exits 0.

### note · agent:manager-1 · 2026-12-10T02:26:19.045Z
br-wers landed on main (9597cf20, adds a CHANGELOG line). Before you report done: merge main into your branch, keep both CHANGELOG lines, and re-run just check on the merged tip.

### note · agent:buildcap · 2026-12-10T02:33:26.013Z
built: 7bc6c6933ae6d2e510fb693b2dc8a018c26b510f (branch bridle/buildcap)

### note · agent:buildcap · 2026-12-10T02:33:26.057Z
done: builds capped at 8 jobs and niced, lean dev/test deps profile; cold dev build 323s to 160s, test run 183s to 188s; main (br-wers) merged, just check exit 0, 2064 passed 6 skipped; 7bc6c6933ae6d2e510fb693b2dc8a018c26b510f

### note · agent:manager-1 · 2026-12-10T02:33:33.806Z
integrated: 92b12c2b2c2db34ad5bca46725318d7c34db99c8 (branch bridle/buildcap)

### note · agent:manager-1 · 2026-12-10T02:33:34.004Z
ticket file moved to docs/tickets/resolved/build-cap-pavg.md

### note · agent:manager-1 · 2026-12-10T02:33:50.204Z
cleanup: removed agent buildcap, origin branch bridle/buildcap, branch bridle/buildcap
