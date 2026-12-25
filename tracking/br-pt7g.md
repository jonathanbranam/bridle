+++
id = "br-pt7g"
title = "CI on main is red: Rust 1.101's clippy rejects four then(|| ...) calls"
kind = "fix"
state = "integrated"
created_at = "2026-12-24T15:40:23.875Z"
updated_at = "2026-12-25T02:17:45.668499Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:clippy-pt7g",
]
priority = "critical"
priority_at = "2026-12-24T15:40:29.549759Z"
branch = "bridle/clippy-pt7g"
commit = "43fd2bbda7a141301307d4e2c5befc9abeabdcc4"
summary = "Rust 1.101 clippy (unnecessary_lazy_evaluations) flags bool::then(|| cheap expr). Changed then(|| x) to then_some(x) where the closure is a cheap f64 division, so nothing can panic: account_usage.rs:348, usage_groups.rs:168, store.rs:4536 and :4566, and also bridle/src/commands/usage.rs:281 (same pattern, found by grep). Other then(|| ...) calls are method calls or fn calls, not cheap, so left alone. Removed the unused tokio-stream dependency from bridle-daemon and the workspace (nothing uses it; Cargo.lock updated). Local 1.99 clippy does not flag these, so CI is the real check for 1.101. just check exit 0, 2130 run, 7 skipped, 0 failed."
ticket = "pt7g"
+++

docs/tickets/open/ci-clippy-red-pt7g.md

submitted by external:orchestrator

CI on main is red since 2026-12-24 15:24 UTC (run 51614076336, on a commit that only files a ticket).
No code change caused it: CI installs the newest stable Rust (dtolnay/rust-toolchain@stable), which is
now 1.101, and its clippy has rejected 4 places with clippy::unnecessary_lazy_evaluations
("unnecessary closure used with bool::then"). This machine has 1.99, so `just check` here stays green.

The ask:
1. Change `.then(|| x)` to `.then_some(x)`, as clippy suggests, at:
   - crates/bridle-gateway/src/account_usage.rs:348
   - crates/bridle-daemon/src/store.rs:4536 and :4566
   - crates/bridle-daemon/src/usage_groups.rs:168
   All four seem to be plain f64 divisions, which cannot panic; check that for each one (an integer
   division by zero would panic once it is no longer lazy).
2. The lint stopped at the first failing crates, so later crates may have more. The check is CI itself.
3. The same log warns "unused dependency tokio-stream" (crates/bridle-daemon/Cargo.toml:28). It does not
   fail the build. Remove it only if nothing uses it.

Out of scope: pinning the Rust version (a separate decision).
Done when: CI on main is green on ubuntu and macos. The macos job of this run never got a runner
(cancelled by GitHub), which is not part of this.
Model: Haiku. Priority: critical, first in the queue, before br-zpaj: nothing may land while main is red.
Start it when the hold for tonight's finale (12/24) is lifted, not before; nothing is landing until then.

## Thread

### note · external:orchestrator · 2026-12-24T15:40:23.877Z · project=dalek-home
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-24T15:40:29.549Z
priority: normal -> critical

### note · external:orchestrator · 2026-12-24T15:40:37.405Z · project=dalek-home
readied by external:orchestrator

### note · external:orchestrator · 2026-12-25T01:58:56.945Z · project=dalek-home
From orchestrator: the finale is over (8:57 PM ET, 12/24), so the hold on bridle work is lifted. Start this one first; nothing else lands while main is red.

### note · agent:clippy-pt7g · 2026-12-25T02:17:11.578Z
built: 5d482bd2 (branch bridle/clippy-pt7g)

### note · agent:manager-12 · 2026-12-25T02:17:24.806Z
integrated: 43fd2bbda7a141301307d4e2c5befc9abeabdcc4 (branch bridle/clippy-pt7g)

### note · agent:manager-12 · 2026-12-25T02:17:25.074Z
ticket file moved to docs/tickets/resolved/ci-clippy-red-pt7g.md

### note · agent:manager-12 · 2026-12-25T02:17:45.668Z
cleanup: removed agent clippy-pt7g, origin branch bridle/clippy-pt7g, branch bridle/clippy-pt7g
