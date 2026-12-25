---
id: br-pt7g
title: "CI on main is red: Rust 1.101's clippy rejects four then(|| ...) calls"
kind: fix
created: 2026-12-24
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-25T02:17:24Z
---

## The ask

CI on main is red since 2026-12-24 15:24 UTC (run 51614076336): CI installs the newest stable Rust, now 1.101, whose clippy rejects four bool::then calls (clippy::unnecessary_lazy_evaluations). This machine has 1.99, so just check stays green here.

Build:
1. Change .then(|| x) to .then_some(x) at crates/bridle-gateway/src/account_usage.rs:348, crates/bridle-daemon/src/store.rs:4536 and :4566, crates/bridle-daemon/src/usage_groups.rs:168. Check that each is an f64 division: an integer division by zero would panic once no longer lazy.
2. The lint stopped at the first failing crates, so later ones may have more; CI is the check.
3. CI also warns unused dependency tokio-stream (crates/bridle-daemon/Cargo.toml:28): remove only if nothing uses it.

Out of scope: pinning the Rust version. Migration: none. Check: just check passes and CI on main is green on ubuntu and macos (a macOS job cancelled with no runner is not part of this). Model: Haiku. Critical: nothing else lands while main is red. Do not start until the orchestrator lifts the hold after the finale on 12/24.
