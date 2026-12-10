---
id: br-pavg
title: Cap bridle builds at -j8 under nice, and adopt the lean dev/test profile (br-fq8z follow-up)
kind: chore
created: 2026-12-10
created_by: external:aide
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: [br-fq8z]
resolved: 2026-12-10T02:33:33Z
---

## The ask

The human approved this on 2026-12-09, verbatim to bridle's aide: "approve fq8z with your recommendation". The recommendation was: cap builds at `-j8` and add a lean dev/test profile, rather than cap at `-j4`.

Background (br-fq8z findings, 2026-11-21, dalek): a cold dev build is 7m23s and 57 CPU-min, then the cold test compile is 6m27s and 44 CPU-min. Both run on all 16 threads, which is what puts the laptop on its knees. `nice -n 19 -j 8` measured about 7 min with half the machine idle; `-j 4` was about 14 min with 63% idle. br-npj2 measured the lean profile (deps opt-level 0, debug 0) at cold dev -60% (2m28s vs 5m58s), with tests running at the same speed. The human's goal (2026-11-21): "I can live with a ~15min CI/CD time IFF that is not destroying the CPU for all other processes on the computer."

Build:
1. **Job cap**: `[build] jobs = 8` in `.cargo/config.toml`, so every cargo build in the repo is capped: worker worktrees, `just`, `cargo install`. An explicit `-j` or `CARGO_BUILD_JOBS` still overrides it, for CI or a human who wants the full machine.
2. **nice**: run the justfile's build/test recipes (check, test, check-affected, clippy, install, and any others that compile) under `nice -n 19` where the OS has it. Keep it simple and portable (macOS and Linux/WSL2).
3. **Lean dev/test profile**: in Cargo.toml, `[profile.dev.package."*"]` goes to `opt-level = 0` and `debug = 0` (deps), replacing today's `opt-level = 1`. Keep the workspace crates' `debug = "line-tables-only"`. Check that the test suite's wall time doesn't get noticeably worse (br-npj2 said the same speed). If it does, say so on the thread with numbers and don't land it.
4. Record before and after numbers on this thread for a cold dev build and a cold `cargo nextest run --no-run` on a quiet machine: wall time, CPU-min, and idle % sampled every 5 s.
5. Docs: document the cap and the override in CLAUDE.md's Build configuration section, plus a CHANGELOG line.

Out of scope: the AWS stack in bridle-mail, sharing targets between worktrees (b7cz), test-suite speedups, and limiting how many workers build at once.

Acceptance: `just check` passes; the before/after numbers are on the thread; the docs are updated.
