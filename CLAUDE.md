# Bridle

Rust workspace for bridle: a daemon + CLI that runs and coordinates headless
Claude Code agents. Read these before changing behaviour:

- `docs/design/agent-host/`: the daemon, API and agent host, as built. **Source of truth for
  the code**, with `docs/design/cli.md` and `docs/design/storage.md` (the database). Keep them
  in step when behaviour changes.
- `docs/README.md`: the docs index and reading order. The rest of `docs/design/` mixes built
  and planned; each doc opens with a Status line saying which (built and in use, built but not
  wired in, planned). Don't treat a designed thing as working, or a planned one as a
  prerequisite, without checking that line or the code. `docs/proposal/build-order.md` says what's next.
- `docs/tickets/open/` and `docs/spikes/open/`: open tickets and spikes, one ticket each.
  File new ones by the conventions in `docs/README.md`. Known v1 bugs and gaps:
  `docs/tickets/open/v1-follow-ups-from-the-build-9c6e.md`.
- `docs/spikes/01-stream-json-findings.md`: verified Claude Code stream-json behaviour.
  Cite it rather than assuming how `claude` behaves.
- **If you are the human's orchestrator** (directing bridle's workforce on this repo):
  `bridle prime orchestrator` (the role, the newest handover note and the startup steps).
  The machine's one orchestrator lives in its home project, `<host>-home` (override:
  `[machine] home_project` in `~/.bridle/config.toml`); run it and message it there
  (`bridle send external:orchestrator --project <host>-home`), never `--project bridle`.

## Layout

```
crates/bridle-claude   stream-json client (no daemon knowledge)
crates/bridle-api      wire types (types.rs is the contract) + HTTP/SSE client + discovery
crates/bridle-daemon   store (SQLite), supervisor, containment, worktrees, config, axum server
crates/bridle-tui      `bridle tui` (bridle-api only)
crates/bridle-docs     documents and specs: read, search, link resolution, guarded write (daemon + gateway)
crates/bridle-gateway  `bridle gateway`: the human web UI's API
crates/bridle-mail     `bridle mail run`: the email bridge
crates/bridle-spec     spec-file parser behind `bridle workflow spec`
crates/bridle          the `bridle` binary: clap CLI; `serve` runs the daemon
spikes/stream-json     spike 01 (standalone, excluded from the workspace; don't modify)
```

## Commands

```
just check        # fmt-check + clippy -D warnings + nextest: must pass before you're done
just fmt
just test         # cargo nextest run --workspace (nextest recipes take a machine-wide lock:
                  # concurrent runs queue; BRIDLE_TEST_NOLOCK=1 skips it)
just check-affected [base]  # local-only fast path: nextest for changed crates + their
                  # reverse-dep closure (vs. base, default merge-base with main); falls
                  # back to the full suite whenever it can't be sure. Never replaces
                  # `just check`, which always runs everything.
just test-live    # ignored tests that run real `claude` (Haiku; costs tokens) — only when asked
just test-contract  # the Claude Code contract suite (live, ~$0.10), after Claude Code updates — only when asked
cargo test -p <crate>   # when working on one crate
```

## Conventions

- Edition 2024, stable toolchain. `unsafe` is forbidden (workspace lint).
- Errors: `anyhow` in binaries and the daemon's glue, `thiserror` for library error types
  that callers match on. No `unwrap()` outside tests. Use `expect("why")` only for true invariants.
- Async: tokio. Never block the runtime. Wrap SQLite and other blocking work in
  `spawn_blocking`, or keep it short under a mutex.
- Logging: `tracing`. No `println!` in libraries.
- Changing the wire format means changing `bridle-api/src/types.rs`, and all clients
  and the daemon together.
- Tests don't spawn real `claude` unless marked `#[ignore]` and gated on
  `BRIDLE_LIVE_TESTS=1`. Use the fake at `crates/bridle-claude/tests/fake-claude.py`.
- Comments explain why, not what. Match the density of the surrounding code.
- Don't commit unless asked.
- **No Claude Code memory**, ever: it's off in `.claude/settings.json`, and bridle turns it off for
  every agent it spawns. Record anything worth keeping in the repo (docs, tickets, or
  `workflow/base/rules/`). See `workflow/base/rules/memory.none.md`.

## Verification

A task that changes what a user sees in a browser is verified in one (rule
`verify-ui-in-a-browser`): `bridle dev site up` starts a throwaway site in `.agent-site/<name>/`
(own ports, data and login; the UI too when a `bridle-ui` checkout is found), `playwright-cli`
drives it, `bridle dev site down` stops it. See `docs/design/dev-site.md`.

## Build configuration

Builds are kept off the machine's back (br-pavg). `.cargo/config.toml` caps every cargo build in the
repo at 8 jobs (`[build] jobs = 8`): worktrees, `just`, `cargo install`, the daemon's self-upgrade.
Override it with `-j N` or `CARGO_BUILD_JOBS=N` (CI, or when you want the whole machine). The
justfile also runs its build and test recipes under `nice -n 19`; plain `cargo` is capped but not
niced. Dependencies build with `opt-level = 0` and `debug = 0` in dev and test (`Cargo.toml`), so
a debugger or backtrace has no file and line inside third-party crates.

On Intel Macs (x86_64), binaries must be ad-hoc code-signed at link time to avoid crashes in macOS's
system policy daemon. `.cargo/config.toml` adds `rustflags = ["-C", "link-arg=-Wl,-adhoc_codesign"]`
for the x86_64-apple-darwin target. This applies to `cargo install`, test binaries, and worker builds.
The flag is a no-op on arm64 (which signs automatically). See `docs/tickets/resolved/sign-binaries-on-intel-macs-cs7x.md`.

Firewall "Allow" survival (p88z): an ad-hoc signature is a new identity on every build, so the
macOS application firewall re-asks after each rebuild. Run `just sign-setup` once per Mac (works over
SSH, asks for the login keychain password once) to create the self-signed "bridle local signing"
identity (override the name with `BRIDLE_SIGNING_IDENTITY`). Then `just install` and the daemon's
self-upgrade re-sign the installed binary with it; with no such identity (CI, other machines) the
ad-hoc signature stays. `bridle sign binary [path]` does the signing by hand. Plain `cargo build`
in a worktree stays ad-hoc: only the installed binary needs a stable identity.

The firewall's entry is `identifier bridle and certificate leaf = ...`, so the identifier matters as
much as the certificate (br-7bs2): signing always passes `-i bridle`, and installs sign a copy named
`bridle` in a temp dir beside the target and rename it into place (`signing::install`), so the live
path is never linker-signed (`bridle-<hash>`) or misnamed. A launch with another identifier is
blocked until a dialog is answered, and `socketfilterfw --getappblocked` still says permitted. The
daemon logs `installed binary signature before restart` and raises an incident if it cannot reach
its own tailnet address after a start.

Stale firewall entry after a self-upgrade (br-xs25, found on br-ptu8): the gateway logs `cannot connect
to its own address <tailnet ip>:7878`, other machines time out, yet `socketfilterfw --listapps` says
bridle is "Allow incoming connections" and `socketfilterfw --getappblocked` says permitted. The entry
no longer matches the new binary (each self-upgrade is a new inode, and the cert is still untrusted),
so the firewall blocks it silently with no dialog. Recovery, by the human at the Mac (sudo): remove
the entry with `/usr/libexec/ApplicationFirewall/socketfilterfw --remove ~/.cargo/bin/bridle`, then
`--add` and `--unblockapp` on the same path, then `launchctl kickstart -k gui/$(id -u)/dev.bridle.gateway`.
Since doing this on 2026-11-21, self-upgrades have not prompted. There is no doctor check for it yet
(YAGNI until it recurs).

Self-upgrade restarts only the gateway and mail bridge launchd jobs onto the new binary (`launchctl
kickstart -k`). It never kickstarts a job running `bridle serve` (another project's daemon): that
would SIGTERM it with no drain (br-b399). Those daemons upgrade themselves, drained.
