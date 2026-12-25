# The CLI

> **Status (checked 2026-11-21):** Built and in use: the commands under "Built", except the next ones · Built, not wired in: `workflow sync` (run by hand only; the layer hooks it would install reach agents at spawn anyway), `orchestrator prime worker|planner` (no role, hook or skill runs it; the daemon puts the same resolved rules, without facts, guides or components, into every spawned agent's system prompt), `task ready --role` (accepted, ignored) · Planned: the "Planned" block at the end

Most commands are thin clients of the daemon's API
([[docs/design/agent-host/api|API]]); the local ones (`ticket`, `workflow rules|sync|spec|goals|arch|explore|trace`,
`orchestrator prime`, `hook`, `daemon init|doctor|launchd|systemd`, `completions`) say so below.
Every command takes `--json`, which agents always use; humans get compact tables.

## Grouping

Commands are grouped (ticket a67t): `daemon` (serve, stop, restart, doctor, init, launchd,
systemd, rebuild, list), `agent` (spawn, list, show, interrupt, stop, resume, renew, rm, logs),
`task` (the task records plus claim, release, ready, queue, dep, land, conflict, impact, ask,
answer), `usage` (the summary, plus `cost` and `budget`), `orchestrator` (note-session, handover,
prime, wait-for-wake), `workflow` (update, rules, sync, spec, goals, arch, explore, trace) and
the hidden `hook` (statusline, stop-check, arch-guard). `message` (send, inbox, list, show) is the
message group; singular only, listing is `<group> list` (no `agents`/`messages`/`daemons`, br-163f).
`status`, `send`, `inbox`, `queue`, `events`, `wait`, `tui`, `token`, `port` and `probe` stay at the
top level. Every old top-level name (`bridle claim`, `bridle stop-daemon`, `bridle agents`,
`bridle daemons`, `bridle messages`, `bridle prime`, `bridle spec|goals|arch|explore|trace|rules|sync`,
`bridle task impact`, `bridle cost audit`, ...) is a hidden alias that dispatches to the same code
(`normalize` in `commands/mod.rs`). For the `daemon`, `agent` and `message` groups the old name
also prints `warning: bridle X is deprecated; use bridle Y` on stderr (`deprecated_spelling`); the
hook commands and `serve` (spelled by hook settings, launchd/systemd units and scripts) stay
silent. The aliases are dropped in a later release. The sections below use the grouped names.

## Project resolution

Every command that acts on a project picks it the same way (br-3397): `--project`, then
`$BRIDLE_PROJECT`, then the project of the workspace containing the cwd (`.bridle/daemon.json`
walking up, else a registered daemon whose workspace holds the cwd). There is no default project:
with none of the three, a command refuses and names `--project`. Commands that reach a daemon get
this from `discovery::resolve_endpoint` (after `--url` and `$BRIDLE_URL`, except that a typed
`--project` beats `$BRIDLE_URL`: [[docs/design/agent-host/daemon]], "Discovery"); the rest (`session`,
`advisor`, `prime`, `ticket`, `launchd`, `systemd`) call `project::resolve` (`crates/bridle/src/project.rs`).
A command that acts on no project (or only on the cwd's repo) says so.

The `ticket` commands also take their id prefix and ticket files from the named project, never
from the cwd's checkout (br-jehw). From another project's checkout, `--project X` (or
`$BRIDLE_PROJECT`; under `$BRIDLE_URL`/`--url` only a typed flag) uses X's daemon prefix and, for
commands that read or write ticket files (`ready`, `resolve`, `set`, `link`, `check`, `next`, the
stage commands, `show`'s file text), the clone X's daemon registered on this machine. With no such
clone (X is on another machine or has no registry entry), `comment`, `ask`, `answer` and `show`
(thread only) still work, and the others fail saying to run them in X's checkout. `ticket new` is
the exception: it refuses another project's `--project` (br-mggk).

The rule is bridle's first spec, `design/specs/project-resolution.md`. Its executable scenarios
(`crates/bridle/tests/project_resolution_test.rs`) read every command and subcommand from
`--help` and run each from a temp workspace, with the flag, with the environment variable and
outside any workspace, checking which project it acted on. A new command must be classified in
that test's `CLASSES` table. `just check` runs `spec check` and `spec coverage` on bridle's own specs.

Also enforced by tests in `project.rs`: every top-level command in the clap tree must be listed in
its `SCOPES` table as daemon-backed, resolver-backed or no-project with a reason (a new command
fails until its author chooses), and no source file may hard-code a project name as a fallback.
`tests/session_test.rs` covers the behaviour: `bridle session` run from another project's
folder targets that project, and outside any workspace it refuses.

## Dev recipes

Beside the commands, the `justfile` has the recipes the checks use (CLAUDE.md lists the main ones):

- `just test` and the other nextest recipes run under `scripts/test-lock.sh`, a machine-wide lock so only one full test run happens per machine at a time (the others queue); `BRIDLE_TEST_NOLOCK=1` skips it.
- `just specs-check` runs `bridle workflow spec check --require-ids` and `spec coverage --tests crates --require-all` on bridle's own specs (part of `just check`).
- `just gateway-types` regenerates the gateway's ts-rs TypeScript bindings (`crates/bridle-gateway/bindings/`) for `bridle-ui`; the test `committed_types_are_current` fails when they are stale.
- `just deny` runs `cargo deny check` (dependency licence and advisory policy; not part of `just check`).

## Built

```
bridle [--url URL] [--project NAME] [--token T] [--json] <command>

bridle docs [TOPIC]                                             local, no daemon: with no topic, list the topics; with one, print its overview (embedded from `docs/cli/<topic>.md`, written for agents in any project)
bridle report [--since 24h] [--write]                         what happened in this project over the window ending now, as Markdown: features delivered, bugs identified and fixed, pending or blocked work, incidents, and counts (tasks, commits on main); `--write` saves `docs/reports/YYYY-MM-DD.md` (Eastern date, overwritten the same day) and prints the path, no commit; see report.md

bridle up [--install [--force]] [--print-tmux-hooks]            once per machine at boot: find the tmux pane tagged `@bridle=orchestrator`; if none, start a detached tmux session `bridle` (no tmux server running) or a new window (server running) running `bridle session orchestrator` (with `--project <host>-home` when `[projects]` puts that project on this machine, else the project from `$BRIDLE_PROJECT` or the cwd; the output says which), and tag its pane (the window is a shell with the command typed in, started in that project's repo via `-c`, found from its running daemon's registry entry or else the `WorkingDirectory` of its installed systemd unit / launchd plist (so it works at boot before the daemon is up); `bridle session orchestrator --project X` also changes to X's repo itself); running it again starts nothing (one orchestrator per machine). If `~/.bridle/no-autostart` exists it says so, starts nothing and exits 0. `--install` writes a launchd plist (`dev.bridle.up.plist`, RunAtLoad) or systemd user unit (`bridle-up.service`, oneshot) that runs `bridle up`, logs to `~/.bridle/up.log` (the PATH written, here and in every other unit or plist bridle installs (`systemd install`, `mail install`, `gateway install`, `project start`), leaves out per-shell temp dirs: fnm_multishells, /run/user, /tmp; an installed file that still has an fnm_multishells entry is rewritten by the next install without `--force`, br-akwt), prints the load commands and `sudo loginctl enable-linger <user>` (needed for boot with nobody logged in), never runs them; refuses to overwrite without `--force`. `--print-tmux-hooks` prints the two tmux-resurrect hook lines (`@resurrect-hook-post-save-all` writes each pane's tag to `~/.bridle/pane-tags`, `post-restore-all` sets them back) for the user's tmux.conf; bridle never edits tmux config. Per-project boot sessions and a startup cap/stagger are not built (ticket f8f9, slice 1)
bridle gateway [--detach]                                       run the human web UI's gateway, in the foreground or (`--detach`) in a new process group logging to `~/.bridle/gateway.log`, waiting for health and refusing if one already answers at `bind` (needs a fixed port); it re-executes itself when its binary is replaced (exits non-zero instead when it is the launchd/systemd unit's child, so the manager restarts it); `--detach` is refused while the unit is loaded; every stop, start and restart logs its caller to `gateway.log`; it ignores `BRIDLE_AS`, `BRIDLE_PROJECT`, `BRIDLE_TOKEN` and `CLAUDECODE` (warns when set) and always acts as the human; `[gateway] enabled = false` makes it exit 0 without starting (docs/design/human-web-ui.md, "Running it detached"); `[gateway]` in
                                             `~/.bridle/config.toml`: `bind` (default `127.0.0.1:7878`; `0.0.0.0` refused unless `allow_any_interface = true`).
                                             Only this command reads that section, so a bad one fails here and nowhere else. `GET /api/v1/health`
                                             is open; `username` + `password_hash` (argon2) enable `POST /api/v1/login` (JSON `username`, `password`; sets an `HttpOnly`,
                                             `SameSite=Strict` session cookie) and `/logout`; every other `/api/v1` route needs that session, and with no login configured only health answers.
                                             Every other path serves the UI folder (`ui_dir`, default `~/.bridle/ui/`; open, so the login page can load; index fallback; no `..`); its `api-version` file is checked against the gateway's, `ui_version_mismatch` = `warn` (default; logged, shown in health's `ui`) or `refuse` (503 at `/`)
bridle gateway status | stop | restart                          the gateway writes `~/.bridle/gateway.pid` once listening and removes it on exit; `status` prints `running pid .. URL build ..` (`stale binary` when it differs from the installed binary; exit 0) or `not running` (exit 1); `stop` SIGTERMs the recorded pid after checking its command line is a bridle gateway, waits 10 s, never SIGKILLs; `restart` goes through launchd (`launchctl kickstart -k`) or the systemd user unit when the gateway is managed by one (error, no detached fallback, if that fails), else is stop then `--detach`; a detached child (also `bridle serve --detach`) has `CLAUDECODE`, `CLAUDE_CODE_*` and `ANTHROPIC_*` removed from its environment (docs/design/human-web-ui.md, "Running it detached")
bridle gateway hash-password                                    read a password, print its argon2 hash for `[gateway] password_hash`: when stdin is a terminal, prompt "Password:" on stderr, read with echo off, ask to confirm, refuse on mismatch; when stdin is not a terminal (piped), read the line without prompt for script compatibility
bridle gateway install [--force]                              write a launchd plist (macOS, `~/Library/LaunchAgents/dev.bridle.gateway.plist`) or systemd user unit (Linux, `bridle-gateway.service`) that runs `bridle gateway` at login/boot, restarts it on a crash only, and logs to `~/.bridle/gateway.log`; prints the load/unload commands, never runs them; needs a `[gateway]` login first; refuses to overwrite without `--force`
bridle dev site up [--name N] [--ui DIR] [--no-ui] | down [N] [--all] | list   a throwaway second site for clicking through the web UI (docs/design/dev-site.md): `up` makes `.agent-site/<name>/` (gitignored) with its own `BRIDLE_HOME`, a `[gateway]` login (`agent` and a random password), two embedded fixture git repos (`acme-shop`, `acme-docs`), one real `bridle serve` per fixture seeded through the CLI (tasks in several states, a to-do with an open question, a message; no agents, no `claude`), the gateway, and the UI's Vite dev server unless `--no-ui` or `<--ui DIR>/node_modules/vite` is absent (default `../bridle-ui`; a named `--ui` that is missing is an error); daemons take `:0`, the gateway and Vite a probed free port; prints the URL and login (`--json` prints `site.json`: ports, pids with start time and argv, fixture manifest); `down` SIGTERMs only the pids in `site.json` whose start time and argv still match (a reused pid is left alone, and said so), waits up to 60 s, then deletes the directory; `list` shows names, URLs and how many recorded processes are alive; children stay in the caller's process tree
bridle sign setup | binary [path] | install SRC DEST                           macOS: `setup` creates the self-signed "bridle local signing" identity in the login keychain (asks the keychain password once) and sets the key's partition list so codesign needs no prompt; uses the system /usr/bin/openssl (LibreSSL) because Homebrew's OpenSSL 3+ writes a p12 that macOS `security` cannot import; `binary` re-signs a binary (default: this one) with it, or keeps the ad-hoc signature when the identity is absent; it signs a copy with `-i bridle` beside the target and renames it into place, so the live path is never linker-signed or misnamed (the firewall's entry is `identifier bridle` + the certificate); `install SRC DEST` does the same copy-sign-rename from a built binary to DEST; `just install` (cargo into a private root, then `install`) and the self-upgrade use it; the daemon and, on macOS, the gateway connect to their own non-loopback address after a start and raise an incident naming the firewall when it never answers (p88z, 7bs2, t9j4); the self-upgrade restarts only the gateway and mail-bridge launchd jobs onto the new binary and skips any job running `bridle serve`, which would be killed undrained (b399)
bridle daemon serve   [--repo PATH] [--workspace DIR] [--listen ADDR] [--detach]   `--take-over` is removed (53gy): it errors naming `bridle project take-over`
                                              listens on: `--listen`, else `[daemon] listen`, else the `[projects]` port for this project when it is on this
                                              machine (127.0.0.1 + the Tailscale IPv4 address, never 0.0.0.0), else 127.0.0.1:0
bridle project take-over [--repo PATH] [--workspace DIR] [--force]   (alias group of `projects`) make this machine the project's owner and exit; never serves, needs no daemon. Refuses unless the old owner released the project (`project stop`; `--force` for a dead machine, losing whatever it never pushed) and unless origin was reached and bridle/state fast-forwards cleanly. The integration branch may be behind origin (fast-forwarded), level, or ahead (commits a refused push held back: accepted, then pushed once the claim is on origin, or the one `git push` to run is printed if that fails); only real divergence is refused, naming both shas. The `projects sync` ssh calls carry `ConnectTimeout=10` and a 60 s overall limit, and a timeout names the machine (Tailscale SSH check mode waits for a browser login that BatchMode does not stop). Renaming this machine in `[machine] name` alone makes every project's `owner.toml` name the old name, so the pre-push hook refuses every push: after a rename, run `take-over` in every project (local main commits made meanwhile are pushed by it), then start the daemons Commits `owner.toml` (host = `[machine] name`, else `hostname`), pushes and checks origin has it, then (a return trip, d6h6) refuses if a daemon for the workspace is still running (it would keep the moved file open and mint tokens into it; stop it first, br-nbgp), else moves any old `<workspace>/.bridle/bridle.db` (with `-wal`/`-shm`) to `.bridle/db-backups/<date>-<sha>/` and seeds a fresh database's outbox counter above the old one's and above `outbox-seq`, which `project stop` commits beside `schedules.json` (an old release without it seeds from the old database only), then moves the project's `[projects]` entry to this machine (port moves up past one already used here) and runs `projects sync --apply` so every `[machines]` entry matches. A second run changes nothing. Ownership in a transfer: 1 `project stop` on the old machine (below), 2 its `released` mark is the giving up, 3 run this on the new machine, 4 start the daemon there
bridle project stop [--repo PATH] [--workspace DIR] [--yes|-y] [--list] [--machine M] [--leave PATH]   the same on every machine and OS: first refuses unless the project is stable (the "stable project" check of `project preflight`, below; each failure named, nothing stopped); lists what stopping leaves behind (undelivered outbox mail counted, unread messages, active schedules, agent records, events: `bridle.db` does not move; unpushed branches, dirty checkouts and worktrees), asks (`--yes` skips; without a terminal it refuses unless `--yes`), stops the daemon and its agents, pushes `bridle/state` then the integration branch confirming origin has each, pushes a `released` mark in `owner.toml` as the last commit (confirmed too), and only then unloads and disables the project's daemon and mail units (launchd `bootout` + `disable`; systemd `disable --now`; the files stay installed). Any failure is said plainly, exits non-zero, writes no mark and leaves the units as they were; run it again after fixing. `--list` prints the listing and stops nothing. `--machine M` runs it on a `[machines]` entry over ssh like `token pair`: the listing is shown and confirmed here, the stop runs there with `--yes`. Last, on success, it retires the old machine (kx5u K5): adds the clone to `[machine] tools_only` in `~/.bridle/config.toml` (so `bridle serve` refuses there), removes the project's registry entry and the `<workspace>/.bridle/upgrade-*` worktree and build tree, and leaves `bridle.db` in place, saying so; running it twice changes nothing (`take-over` removes the entry again on a return trip). Last of all it tells `external:orchestrator` and `external:aide` in this machine's `<host>-home` (an orchestrator is per machine, br-cxjs) that the project left, with the machine name and the time, by `bridle --project <host>-home send` (the cross-project path: queued and retried); with no `<host>-home` on this machine it says nobody was told. A failed notice is printed and never fails the stop. Serving again on the old machine takes the mark back
bridle project start [--repo PATH] [--workspace DIR] [--machine M]   step 4 of a transfer. This machine must own the project (else it says to run `take-over`); a brand-new project, with no `bridle/state` locally or on a reachable origin, is allowed (the daemon's first run creates the branch and claims the owner), and `take-over` there says to run `start` instead. Installs the project's launchd or systemd unit if missing (`systemd install --project`, so each project has its own workspace), enables it (launchd `enable` + `bootstrap` if not loaded; systemd `daemon-reload` + `enable --now`: starts at boot, restarts on failure) and starts it; also the mail bridge unit if one is installed. Safe to run again. Waits for the daemon, then on every run executes `token pair --projects P` (the same code: no second minting path; it keeps working tokens and prints `minted N, kept M` per machine, so a fresh database gets its role tokens back; role tokens are narrowed to P, but the peer phase and the final check cover every machine's projects, so other machines' peer entries toward a moved P are re-minted too (br-eg64); an unreachable machine is named, the start fails, and the error prints `bridle token pair --projects P` to finish; its ssh calls time out after 10 s to connect and 60 s in all). If `take-over` just claimed the project, it then re-adds the scheduled messages `project stop` committed to `bridle/state` as `schedules.json` (a one-shot already past is reported, not added). Unless `[machine] mail = false` (one line, bridge skipped) or mail is on but AWS credentials are missing (one warning, bridge skipped, not a failure; `bridle daemon doctor` warns too), it then copies the old owner's `[mail]` section into this machine's `config.toml` if missing, and its `mail.key` (0600, over ssh) if this machine has none (else it says replies to mail sent from the old machine will fail verification), installs the mail bridge unit (`mail install`) and starts it (`project_mail.rs`); a project with no `[mail]` entry is untouched. The old machine is the `from` that `take-over` records in `moved-in.json`. After a take-over it then tells `external:orchestrator` in this machine's `<host>-home` that the project arrived, from where, and what is pending (schedules carried, mail bridge moved); with no `<host>-home` it says nobody was told, and a failed notice never fails the start (br-cxjs). The pending work is kept in `<workspace>/.bridle/moved-in.json` until all of it succeeds, so a failed run is repeated. Tokens need a daemon to mint them, which is why this is here and not in `take-over`. `--machine M` runs it over ssh
bridle project preflight [--repo PATH] [--to MACHINE [--path CLONE_PATH]] [--leave PATH]   read-only checks that the project can move, as a list of named checks (pass or FAIL with a message; exits non-zero on any FAIL; `--json` prints them). "absolute paths" refuses a `workflow` or `system_prompt` in `.bridle/config.toml` that is absolute or starts with `~`, naming file, line and key; fix it by hand (bridle never rewrites it: where the workflow comes from is a decision). "stable project" (kx5u K3, also run and enforced by `project stop`) fails while a ticket is claimed or built, an agent runs, a `bridle/*` or `integrate/*` branch is ahead of the integration branch, the integration branch is not on origin (`project stop` skips this one: it pushes that branch itself), the main checkout is dirty (untracked files count; `--leave PATH`, repeatable, lets a named path through and lists it as LEFT) or the outbox holds undelivered mail; it never commits or pushes. `bridle daemon doctor` warns on the same scan ("portable paths"). `--to MACHINE` (a key of `[machines]`) adds the new machine's checks, each a snippet run over ssh (`preflight_remote.rs`): reachable (else the ssh error, and nothing more), clone present (asks before `git clone`; `--path` names the clone's path on the new machine, `~` meaning its home, and the clone check, the clone command and the push probe all use it; without it, OLD's path under `$HOME`, else `~/work/<project>-workspace/<project>`), bridle version at least this one's, `claude` login, `gh auth`, git push access (a dry-run push of a probe branch), the first word of `[commands] check`, tmux, timezone offset, WSL systemd and linger, AWS credentials when `.bridle/config.toml` has `[mail]` (skipped where that machine's config has `mail = false`); locally the NEW `[machine] name` equals the target's key (what `take-over` records), the host name resolves, and the `projects sync` comparison (no `--apply`) shows no difference. A failure says what to run on the new machine
bridle project drain [--repo PATH] [--undo] [--leave PATH]   the step before `project stop` (kx5u K4). Sets the daemon's hold (`POST /v1/project/hold`, human and `external:orchestrator`; `held` in the status): new claims and spawns are refused with a conflict, running agents keep their turns and messages flow; only this project's daemon is held, and the hold has no expiry. Announces the move to every running agent and registered session once, then polls the stable-project check (as `project stop` runs it, minus the unpushed-branch test) with no timeout, printing and messaging `orchestrator` (the project's own role, and `external:orchestrator` in this machine's `<host>-home`; with no `<host>-home` it says only the project's role is told, br-cxjs) at the start and on every change in what it waits on, and naming a list unchanged for 30 minutes to `orchestrator` and `aide`. Each poll it also stops every agent that is idle, has no held or unacknowledged message (its announce turn has run) and no claimed ticket; `project stop` does the same before its stability check (br-jqf9). Returns when nothing is left. The hold is kept in the database (`meta` key `project.held`) and restored at daemon start, so a restart keeps it; only `--undo` lifts it. `--undo` lifts the hold. Known drain bugs (br-ef3u, br-8swr) are watched for by hand
bridle daemon stop                            prints "requested shutdown", "acknowledged; the daemon is stopping N agents,
                                              up to Ns" (the daemon's stop_grace + 5 s), "N agents still running" as the count drops,
                                              then "shutdown complete (Ns)"; after 60 s it errors, pointing at `bridle daemon list`
                                              and <workspace>/.bridle/daemon.log
bridle daemon restart --cancel | --postpone <dur>   (human, orchestrator, managers; br-cvfu) `--cancel` ends a pending drain (a restart or an upgrade waiting for its quiet point), the daemon keeps running; `--postpone 30m` (`s`/`m`/`h`/`d`) starts no restart or self-upgrade and holds a pending drain's quiet point until then, so a land can finish; `bridle status` shows `upgrade    postponed until HH:MM`
bridle daemon restart [--upgrade]                restart the daemon in place (orchestrator or human) after draining it: no new turns until no agent is mid-turn, with no timeout (there is no `--wait`; the command always blocks until the new daemon answers); prints the commit and the agents to
                                              resume, then "the daemon is back" (seen as the health call failing then answering, or as `started_at` in the health reply changing, so a restart faster than one 500 ms poll still counts). While it drains, `bridle status` shows `restart draining; waiting on <holders>` (every holder named, `; `-separated; `stale?` on a busy agent whose process is gone; `upgrade <sha> draining; ...` for --upgrade). --upgrade first builds the newest green-CI commit on main (with `self_upgrade = "release"`: installs the newest release of `release_repo` newer than the running binary; background; prints "building <sha>" or "nothing to upgrade" and returns; the daemon restarts itself after the build)
bridle daemon init [--repo PATH] [--name N] [--integration BRANCH] [--stack S]  scaffold .bridle/config.toml + .gitignore; never overwrites. A project with no `workflow` (and no `workflow/base/` in the repo) also gets the base workflow vendored into `.bridle/workflow/` (uncommitted; you commit it): copied from the clone this binary was built from if it's still there, else `git clone --depth 1 --branch v<version>` of `workflow_url` (machine `~/.bridle/config.toml`; default the bridle GitHub repo). A fetch failure is an error.
bridle workflow update [--repo PATH] [--to TAG]   re-fetch the vendored `.bridle/workflow/` (from the local clone, or the tag: `--to`, else this binary's) and print added/changed/removed files; the only thing that ever changes it. Errors if the project isn't vendored.
bridle daemon doctor  [--repo PATH] [--strict]       check the project's setup, say what to fix; exit 1 on a failure (--strict: on a warning too)
bridle daemon launchd install [--repo PATH] [--workspace DIR] [--force]   macOS: write the LaunchAgent plist, print launchctl commands
bridle daemon launchd uninstall                    remove the plist, print the bootout command
bridle daemon systemd install [--project P] [--projects-dir DIR] [--force]   Linux: write a systemd user unit per project `[projects]` puts on this machine, print the systemctl and linger commands
bridle daemon rebuild [--from-origin]              first fetches origin/bridle/state (fast-forward only); reconstructs tasks/edges/open_questions/claims
                                              (claims.toml) from the state branch alone; the migration path for a fresh
                                              clone with no bridle.db yet; also restores the handover notes (handovers/<id>.md)
bridle daemon list                              # every running project daemon on this machine, with agent counts
bridle ci                                   # the latest CI result on the integration branch: sha, conclusion, age, url, and on a failure a second line saying what failed (jobs, steps, failing tests, first panic); --json prints the CiStatus (null if none). Exit 0 only on success, so a manager can gate a merge on it without gh. Needs [ci] github; the result is the daemon's in-memory last result, filled from GitHub's recent runs as the daemon starts (empty only if none of them has finished)
bridle status                               # daemon, agents, an `outbox <project> N queued, unreachable <age>` line per destination with mail waiting, the installed bridle-ui (a `ui` line from `bridle-version` in the daemon machine's UI folder, `[gateway] ui_dir` else `~/.bridle/ui/`: release tag, bridle-ui commit and commits behind main, or `none installed`, `installed without a bridle-version` (e.g. `npm run install-ui`) or `version unreadable`; main is the local clone of a `bridle-ui` project in the daemon registry, else "unknown" with the reason; no network), machine load (1-minute average, per core, and HOLDING spawns while over [machine] load_per_core), active incidents, Claude Code version, the last wake delivered and whether a waiter is open, last CI result (sha, conclusion, age, url) when [ci] github is on; state branch push (age, or the failure) when [state] push is on
bridle agent spawn   <role> [--name N] [--prompt TEXT | --prompt-file FILE]
               [--worktree [--base REF] | --in-repo | --cwd PATH] [--model M]
               [--allow-tool TOOL ...] [--env KEY=VALUE ...] [--ignore-budget]
               [--component ID ...] [--ticket ID]   # --ticket: refused while the ticket is settling (br-85hs)
bridle agent list  [--all] [--all-projects]   --all-projects: every project in the local registry (not other machines), a PROJECT column; a daemon that does not answer is listed as `unreachable: <why>` (`--json`: `[{project, items, error}]`)
bridle agent status  [<name>]   the daemon's diagnosis (br-abnq, [[agent-host/agents]] "Diagnosis"): for an agent (name or id), a session (`aide`, `advisor[/<name>]`, or its Claude Code name) or `orchestrator`: first line `working` | `listening` | `stuck: <why>` | `not running` | `unknown: <why>`, then process, context against the `[sessions]` steps, handover, Claude Code's status and since when, listener, unread and oldest age, last activity and notes (blocked tool call, API error, usage budget, held, draining); with no name one line per running agent, session and orchestrator. Exit 0 for any verdict; unknown name 404; daemon unreachable prints `unknown: daemon unreachable`, exit 3. `--json`: `{reports:[...]}`
bridle agent show    <agent>
bridle send    <name>[@<project>] [TEXT | --text-file FILE] [--question] [--when now|idle] [--reply-to ID] [--task ID]
bridle send    --reply-to ID[@<project>] [TEXT | --text-file FILE]   # no recipient: to the sender of ID, on the project it listens on. ID@<project> is the message as <project>'s daemon numbered it (what delivered messages print; works from any checkout); a bare ID is the caller's own daemon's, and a typed --project its sender is not on is refused (br-rvqg, br-n8eg, agent-host/messages.md). Senders are printed as <name>@<project>
bridle schedule add  [--to <principal>] (--at <time> | --cron "<expr>") [--tz <IANA>] (--message TEXT | --message-file FILE|-)
                     # the daemon sends the message to <principal> (default: me, an agent or external) at the time; --at is RFC 3339 or "YYYY-MM-DD HH:MM" in --tz (default [schedule] timezone, America/New_York);
                     # --cron is 5 fields in --tz (DST: a skipped local time is skipped that day, a repeated one fires once). Prints the id and the next fire time (schedule zone, and UTC). A past --at or a cron that never fires is refused
bridle schedule list [--all]                # my schedules, those I set and those others set that target me, the latter shown "(set by X)" (the human sees everyone's); --all adds finished ones
bridle schedule rm   <id>                   # mine (the human: any; externals count as mine too)
bridle message show <id>                    # how far a message got: `queued` (in my daemon's outbox), `arrived` (on the recipient's daemon, recipient not yet woken), `delivered` (received; also read, for now); an `o-` id from `send` to another daemon, or an `m-` id
bridle recipients                           # who I can message here (human, agents, external principals, visitors) and which other daemons I can reach with `--project`
bridle message list [--for P] [--last N] [--since 30m] # recent messages for me (default) or P: id, from, sent/delivered/read times, channel of each; bodies only for my own, headers only for others (a display rule of the CLI, not a boundary: GET /v1/messages still returns bodies); never marks anything read
bridle inbox   [--all] [--mark-read]        # messages to me, plus every task's open question (list); an agent's or external principal's listed messages are marked read
bridle inbox show <id> [--mark-read]        # show one message in full; for the human it leaves it unread unless --mark-read, for an agent or external principal it marks it read
bridle inbox read <id>...                   # mark one or more messages read
bridle inbox unread <id>...                 # mark one or more messages unread again (human only; others get 403)
bridle task ask     <task-id> TEXT [--to WHO]         question against a task; blocks it until answered, and sends a pointer message (kind question) to WHO (agent, role:NAME, external:NAME, human); default: the caller's spawner, or human
bridle task answer  <task-id> TEXT                    answers a task's open question; frees it to be ready again; sends the asker a pointer (kind answer)
bridle task claim   <task-id>                         claims a ready task for the caller: planned -> claimed
bridle ticket release <task-id>                         releases the caller's own claim: claimed -> planned
bridle task ready   [--all] [--role R]                the highest queue tier with a startable task (planned, deps met, no open question, unclaimed)
bridle task ready   <id>                                 pending -> open for a row with no ticket (`ticket submit`; a ticketed row is refused, use `ticket ready`): approve the task for the PM (orchestrator or an advisor with the human's approval; a manager for its own small fix inside approved work; not workers, the PM or visitors). The daemon messages the PM (else the orchestrator) that it is open, and returns it to `pending` with a note if nobody plans it within `[tasks] open_stale` (default 4h). `bridle status` lists pending tasks
bridle queue                                     read-only: claimed tasks with their worker, then the tiers in rank order
bridle queue set --tier T,T... [--tier T,T...]   replace the whole queue, one --tier per tier (PM, orchestrator or human only)
bridle queue add-tier <task>...                  append one tier at the back (PM, orchestrator or human only)
bridle ticket link <id> <KIND> <other> [--rm]   KIND: blocked-by|parent|related (edit the frontmatter, and commit the file when on the integration branch; the daemon indexes it) or duplicates|supersedes (an edge on the daemon); replaces `task dep`
bridle ticket comment <id> [TEXT | --text-file F] [--notify AGENT | --for-human]   add a note to the ticket's thread; `--for-human` records it as the human's words relayed by you (advisor, aide, orchestrator, product manager only; `ticket next --comments` counts it) (br-72t9, br-ggbx; same as `task comment`, found by ticket id)
bridle ticket ask <id> TEXT [--to WHO]  /  bridle ticket answer <id> TEXT   a blocking question on the ticket's thread, and its answer (same as `task ask` / `task answer`)
bridle ticket show <id>                          the ticket file, then its thread (`--json`: the rows that carry it)
bridle ticket next <id> [--comments]             the next unblocked stage of a version 2 ticket: its rule, template, output path and dependencies; refuses on an unsigned gate, says "prepared" when none is left; `--comments` adds the human's comments since the stage was last written; `--json`. See [[docs/design/stages]]; the designers the daemon spawns for each stage run it
bridle wait    <task> [--until STATE] [--or-message] [--timeout SECS]   block until the task changes state; exit 4 on timeout
bridle agent wake <identifier> [--timeout SECS] | --stop [<identifier>]   (cap and default 6900 s = 1 h 55 min) blocks until the daemon decides that principal should wake (reason: it has an unread message, which includes the `task_update` lines about tasks it watches); prints each message (id, sender, text) (`--json`: `{reasons:[{reason,message_ids,messages,task?,event?}]}`); a non-human caller's messages stay unread until the same session (`BRIDLE_SESSION_PID`) next runs `bridle agent wake` or `bridle inbox`, which acknowledges them (a lost waiter loses nothing; another session of that principal is offered them again; no timeout, the sender is not told), the human's are never marked; refused with stdout discarded (`> /dev/null`; a shell `&` can't be detected without a tty, so it is not checked); exit 0 woken, 4 timed out, 5 superseded (a newer wait from the same session, `BRIDLE_SESSION_PID`, replaced this one, or `--stop` ended it; reason `superseded`; nothing marked read; the open wait's own hand-over is not acknowledged by it; a wait with no session replaces nothing), 6 the daemon is restarting or shutting down (reason `daemon_stopping`, `text` says why; stderr; for an upgrade the text adds the UTC time, `from` commit and "back in ~N s" when a restart has been timed, and `--json` carries them as the reason's `detail`: `{reason: "upgrade", at, from, to, expected_back_secs}`); it prints `waiting as <identity> (pid N, timeout S s)` on stderr first; `--stop` ends this session's open wait through the daemon, or with an identifier that identity's waits (own only; the human any), printing `stopped N wait(s)` or `no wait open`; caller must be that principal (or the human), else 403
bridle agent interrupt <agent> [--drop-held]
bridle agent stop    <agent> [--now]      bridle agent resume <agent> [--ignore-budget]
bridle agent renew   <agent> [--ignore-budget]    stop + fresh process/session, same worktree/branch/role/model
bridle agent rm      <agent> [--force] [--delete-branch]
bridle agent logs    <agent> [--follow] [--raw] [--since LINE]
bridle events  [--follow] [--since SEQ] [--agent A] [--kind PREFIX] [--message ID] [--to P]
bridle usage   [--by role|model|agent] [--since DURATION]   # DURATION: <n>s|m|h|d, e.g. 30d
bridle usage --by name|session [--since DURATION]           # role -> name (-> session) tree, hosted + external, share-of-week estimates (GET /v1/usage/groups)
bridle usage --agent NAME|ID [--bucket hour|day] [--since DURATION]   # one agent instance's usage over time, removed agents too (GET /v1/usage/agents/{id}/series; usage-and-budget.md)
bridle usage --week                                         # the current week from the reset: days, five-hour windows, peaks, hits (GET /v1/usage/periods)
bridle usage --history WINDOW [--since DURATION]            # the window's rate-limit readings over time (five_hour, seven_day)
bridle usage cost audit [--check]                 static: size of what bridle injects into agent context (usage-and-budget.md)
bridle tui                                  interactive terminal UI: agents list, live event tail
bridle usage budget [--schedule]                  usage governor status, or the whole resolved schedule; `--json` shares `next_change`/`override`/`schedule[].span` with `bridle focus` (usage-and-budget.md)
bridle usage budget hold [--for D | --until HH:MM] | release          idle the account for the human / end the hold early
bridle usage budget override <period|default> [--until HH:MM] | override-clear   force a schedule period's thresholds / revert
bridle usage budget max-workers <N> | --clear     live worker cap, lost on daemon restart
bridle token create <name> [--print]        with a known project (--project, or the cwd's daemon) the token is saved in
                                             ~/.bridle/credentials.toml and not printed unless --print; with --url it's
                                             printed once. A name with `@` is refused
bridle token create <name> --machine <m>    a visitor, `external:<name>@<m>`, for a principal on another machine: always
                                             printed once, never saved here; paste it into that machine's credentials.toml.
                                             `token create human --machine <m>` mints `human@<m>`, the human on
                                             another machine (principals.md)
bridle token pair [--machines m,..] [--projects p,..] [--roles r,..] [--tokens role,peer] [--rotate] [--dry-run]
                                             human only. Sets up role tokens between machines over ssh (`ssh <host>` running bridle, found on the
                                             remote PATH or in ~/.local/bin or ~/.cargo/bin; a missing bridle is reported as
                                             "bridle not found on <host>", ssh exit 255 as "<host> unreachable"), like ssh-copy-id. Every selector defaults to all (this machine
                                             plus every [machines] entry; every project there; every role in the token-role list);
                                             naming some narrows to exactly those, and there is no exclude. Writes `[<role>] <project>`
                                             for a daemon on the same machine, `[<role>.<machine>]` for another's (`human` only for
                                             other machines: `human@<machine>`). An entry that works (GET /v1/status) is kept, so a
                                             second run changes nothing; `--rotate` replaces working ones (a peer token too: the receiver's
                                             mint takes `replace`, one upsert, so the old token stops as the new one exists); `--dry-run` mints and
                                             writes nothing. An unreachable machine is reported and skipped and the exit is non-zero. Each ssh step is said on stderr as it starts and ends (`<project> on <machine>: <step> ...`, then `ok` or `failed: <why>`), so a long run shows it is working; once a machine fails to connect (ssh 255, a timeout, refused) its remaining steps are skipped without waiting, said once on stderr, and named in a closing line on stdout (`machine M unreachable: skipped N steps`), with a non-zero exit (br-4wu6). Peer tokens are made first (a daemon checks it can forward to a visitor's home before minting the visitor's role token), and `--projects` narrows only the holders and the role entries: the peer entries point at every project, so a machine's first project pairs in one run.
                                             Tokens go only through ssh stdin/stdout, never argv or output. After adding a role (it
                                             joins `TOKEN_ROLES` in token_pair.rs) or a machine, run it once more. `--tokens peer` is
                                             the default also pairs `peer` tokens: the receiving daemon mints `peer:<sending machine>` and the sender's file gets
                                             `[peer] <receiving project>`, for every project that sends to every other (same machine too);
                                             `[mail] peers = false` in a project's config leaves it out both ways (role tokens still
                                             minted). A role token held for another machine's daemon is minted with a home (br-eurm; the orchestrator's is the holder's `<machine>-home` when it has one, br-gr3v; otherwise the
                                             same-named project on the holder's machine, else the role's project there, else its first
                                             project; `pair-mint --for <m> --home <p>`), and one with no home counts as not working
                                             (`GET /v1/status` carries `visitor_home`), and so does one whose recorded home differs from the home it would be minted with now (br-8usa: `pair-check --home`; a principal that moved to `<host>-home` follows on a re-pair), so a plain run re-mints it and replaces the
                                             holder's entry: no revoke and `token create --home` by hand. `bridle daemon init` runs it for the new project when its daemon is already up, and
                                             otherwise lists it as a next step. On the holder's own machine the orchestrator's token for every daemon except its `<machine>-home` stays a DIRECT token (full orchestrator rights: ready, comment, queue) that records that home, so those daemons forward its wakes and mail to the home (br-gr3v, br-j86p; `pair-mint --direct` revokes the visitor token an earlier pair made, and `pair-check` refuses a visitor token on the holder's own machine, so a re-run replaces it). Only visitors from other machines have the visitor limits. With no `<machine>-home` those tokens stay direct and pair and check end with a `note:` naming the projects that do not forward (br-8rdn). Spec: design/specs/token-pairing.md.
                                             Its last step (not on `--dry-run`) is `token check` over everything selected: one
                                             `check <machine> <role> -> <daemon>/<project>: accepted|refused: <reason>` line each, and
                                             the exit is non-zero if any is refused (br-su62).
                                             Hidden helpers it runs: `token pair-projects|pair-check|pair-mint|pair-store|
                                             pair-peer-held|pair-peer-active|pair-peer-mint`.
bridle token check [--machines m,..] [--projects p,..] [--roles r,..] [--tokens role,peer] [--json]
                                             read-only (mints and writes nothing). Tries every selected credentials entry from the machine
                                             that holds it against the daemon it is for (the same `pair-check` helper and selectors as
                                             `token pair`, so the two cannot disagree; a peer entry is held plus a live `peer:<machine>`
                                             on the receiver). One line per machine, role and project: `accepted`, or `refused: <reason>`
                                             (invalid token, visitor token has no home, unreachable, no entry). Non-zero if any is refused
                                             or a machine is unreachable. Text mode then adds `note:` lines naming the projects whose
                                             daemons do not forward wakes and mail to the orchestrator (br-8rdn): all but the waited-on one
                                             when the machine has no `<machine>-home`, or, with a home, those whose orchestrator visitor
                                             token is refused. The orchestrator runs it at every start. `--json` prints an array of
                                             `{machine, role, daemon, project, accepted, reason}`.
bridle token create --peer <m>              a peer token, `peer:<m>`, for the daemons of machine <m> to forward mail here: always
                                             printed once; paste it under `[peer]` in the sender's credentials.toml, keyed by this project.
                                             <m> is the machine that SENDS here, not this one; one per receiving project per
                                             sending machine. E.g. dalek sends to project notes: on the receiver,
                                             `bridle token create --peer dalek --project notes`; on dalek, `[peer]` / `notes = "<token>"`.
                                             A second one for the same <m> is refused (`peer:<m> already exists`); replace it
                                             with `bridle token revoke peer:<m>` first
bridle token list                           name, created-at, revoked-or-not; never the token itself
bridle token revoke <name>                  human only, external tokens only (an agent's own token is
                                             revoked through `bridle agent rm`, not this); also removes its
                                             credentials.toml entry for the project
bridle hook statusline                      Claude Code statusLine command; local only, no daemon call
bridle completions <zsh|bash|fish|elvish|powershell>   print the shell completion script generated from the clap definition, never drifting from the CLI. Static completions only (subcommands, flags, enum values like `--kind`). Install once with `bridle completions zsh > ~/.zfunc/_bridle` (and add `fpath=(~/.zfunc $fpath)` to ~/.zshrc); bash via `bridle completions bash > ~/.local/share/bash-completion/completions/bridle`; local only, no daemon call
bridle migrate [--dry-run] [--project NAME | --all | --only ID]   apply the project migrations this bridle ships that the project hasn't had yet, in order, once each ([[docs/design/migrations|migrations]]). Default: the current repository; `--all`: every registry project, one at a time, stopping at the first failure and naming the ones done. `--dry-run` prints what would change and writes nothing. `bridle serve` also runs them at start-up unless `[migrations] auto = false`. Opt-in migrations are skipped (listed as pending-manual) and run only with `--only ID`. Records in the project (`.bridle/migrations.toml`, `.bridle/migrations.log`) and, if its daemon answers, as a `project.migrated` event
bridle orchestrator note-session            the orchestrator launcher's SessionStart hook: writes $BRIDLE_HOME/orchestrator.session
bridle orchestrator hold [--reason T]      human only: stop the supervisor relaunching (stored; survives a restart; shown in `bridle status`)
bridle orchestrator release                human only: clear the hold; relaunches on the next tick (autostart = false in ~/.bridle/config.toml also keeps it down; no restart needed to flip)
bridle orchestrator clear-recovery          leave the supervisor's recovery mode (removes $BRIDLE_HOME/orchestrator.recovery)
                                             from the hook JSON on stdin; local only; never fails
bridle review add|remove|list <path>          documents under review (x8jt): edits `.bridle/review-documents.txt`; the daemon wakes a document's
                                             agent on new comments (docs/design/agent-host/daemon.md, Document review)
bridle review resolve <path> c3               closes a comment thread: appends `resolved by human, <time>` to it in the file (ticket ehv6)
bridle review now <path> [--resend]           sends the document's pending comment threads to its agent at once, skipping the quiet period;
                                             marks them `[sent YYYY-MM-DD HH:MM EDT]` in the file; marked threads stay out unless --resend
bridle link <ID|PATH>                                           local, no daemon: the bridle UI URL from `[gateway] public_url` (project config over machine config), needing the project: a ticket ID `br-xxxx` or bare `xxxx` (printed qualified, `br-xxxx`) gives `<base>/p/<project>/tickets/<id>`; the gateway also opens bare and ticket-file ids (br-wayb); a repo-relative document path gives `<base>/p/<project>/docs?path=<path>`; a requirement or scenario ID (`r-xxxx`, `s-xxxx`) gives `<base>/p/<project>/specs?path=<file>#<id>`; a ticket ID of a task the human holds (a to-do: claimed by `human`) gives `<base>/p/<project>/todos/<id>` instead, when the daemon answers the lookup (otherwise the ticket URL; br-bnfs); the gateway marks such tasks `todo: true` in its task summary and detail, and the UI opens the to-do page scrolled to that to-do for them, also when the id is typed into the ticket page; prints nothing and exits 0 when unset (yfjc, zqnp)
bridle focus [--schedule] [--json]          local, no daemon: the `[[focus]]` period in effect and when it ends, the next change and the override file
                                             (active or pending); `--schedule` lists every period; `--json` one object (`current`, `next_change`,
                                             `override`, `schedule`), like `bridle budget` (br-2ae8)
bridle focus gate                           the UserPromptSubmit hook of focus hours (cvaq): in a `quiet` `[[focus]]` period prints
                                             nudge context on the first prompt and every 5 min after; silent otherwise; never fails
bridle orchestrator handover ...                       alias of `bridle handover ...`; `handover done` is a deprecated hidden alias (prints a note; the marker only)
bridle handover write --file <path>|- [--no-restart]  record your handover note (any principal; keyed by your identity and the project), print its id, then signal "restart me" for your own session (see handover below)
bridle handover list [--role R] | show <id> | latest [--role R]     the notes, newest first · one note · the newest
bridle mail run                              the email bridge for this project: inbound mail, question mails, daily digest (docs/design/mail.md); runs as external:mail
bridle mail install [--force]                 write a launchd plist (macOS, `dev.bridle.mail.<project>.plist`) or systemd user unit (Linux, `bridle-mail-<project>.service`) that runs `bridle mail run` as `external:mail` at login/boot, restarts it on a crash only, logs to `~/.bridle/mail-<project>.log`; prints the load commands (and `loginctl enable-linger`), never runs them; refuses with `[machine] mail = false`, without a `[mail]` config and a `mail` token, and to overwrite without `--force`
bridle mail uninstall                        remove that file, print the unload command
bridle orchestrator wait-for-wake [--timeout SECS]                  the orchestrator's background watcher: waits for a wake condition, prints it and exits 0 (6 with the reason on stderr when the daemon is restarting or shutting down; `nothing` at the timeout, default and cap 6900 s); external:orchestrator only
bridle hook arch-guard                      Claude Code PreToolUse hook: blocks design/architecture/ edits outside an arch-revision task
bridle hook link-check                      Claude Code Stop hook (orchestrator, advisor, aide sessions): once per reply, asks the agent to link task/ticket IDs it named without a link
bridle hook waiter-check                    Claude Code Stop hook (orchestrator, advisor, aide sessions): once per turn, reminds a session ending it with no wake open
bridle case-check                          exit 1 naming each pair of git-tracked paths that collide case-insensitively (typescript pack check-command backstop)
bridle hook case-guard                      Claude Code PreToolUse hook (Write/Edit/NotebookEdit): refuses a path that collides case-insensitively with an existing sibling
bridle hook search-guard                    Claude Code PreToolUse hook (Bash): refuses whole-disk and home-folder searches (find / or ~, mdfind, locate, du/ls -R/grep -r/rg rooted there)
bridle hook kill-guard                      Claude Code PreToolUse hook (Bash): refuses kill-by-name (pgrep | xargs kill, kill $(pgrep), pkill in a compound command)
bridle hook stop-check                      Claude Code Stop hook for the worker role; refuses to stop
                                             with an unreleased claim and no thread entry since claiming
                                             it (docs/design/coordination.md); never fails
bridle workflow rules explain <id>                   which layer wins a rule id, and what it shadowed
bridle workflow rules diff --project-layer           everything the project layer does differently from
                                             the base/pack layers below it
bridle workflow rules explain|diff ... --component <id>  the same on top of that component's chain (L4,
                                             root-most ancestor first); diff shows what each
                                             component layer changes instead of the project layer
bridle workflow sync                                 renders resolved workflow layers into CLAUDE.md's
                                             managed block, .claude/skills, .claude/agents and
                                             .claude/settings.json's hooks; local only, no daemon call
bridle workflow arch list [--invariants] [--root DIR]   lists architecture elements (id, `invariant` flag, title,
                                             file:line) from `*.md` under DIR (default
                                             `design/architecture`); a missing or duplicate `a-` id
                                             is an error (diagnostics on stderr, exit 1); --json
                                             prints the elements with their text; local only
bridle workflow arch propose --title T (--argument TEXT | --argument-file FILE|-) [--arch-root DIR]   creates an `arch-revision` task with the proposal
                                             (daemon call); validates that the architecture
                                             directory exists locally
bridle workflow trace down|up <id>  [--goals DIR] [--arch DIR] [--specs DIR]   walks the trace links across
                                             `design/goals`, `design/architecture` and `design/specs`:
                                             `down` lists everything depending on the element, `up` what it
                                             rests on, up to the goals (indented by distance; --json gives
                                             rows with `depth`); an unknown id, an unknown link target or
                                             any parse error is an error (exit 1); local only
bridle workflow trace orphans                         requirements with no `traces=` (a warning on stderr, exit 0)
bridle workflow trace suspect                         links whose recorded `@hash` differs from the upstream element's
                                             current hash (id, file:line, upstream, recorded, current; --json
                                             prints them); exit 1 if any
bridle workflow trace confirm <id>                    rewrites that requirement's link hashes to the current ones; edits
                                             only the heading line, the rest of the file byte-for-byte
bridle workflow explore check [paths...]              checks exploration findings frontmatter (default `design/explore`);
                                             diagnostics on stdout, exit 1 on any error; local only
bridle workflow explore new|conclude|abandon <id>     scaffolds `design/explore/<id>/findings.md` (status open;
                                             refuses to overwrite) or rewrites just its `status:` line
bridle pane tag <name>                       set the @bridle tmux pane option to the given name (errors
                                             if not in a tmux pane); used by launcher scripts
bridle pane untag                            clear the @bridle tmux pane option (errors if not in a
                                             tmux pane)
bridle project setup [NAME|URL] [--remote URL] [--root DIR] [--main|--adopt] [-y] [--repo PATH] [--workspace DIR] [--check]   (br-xtgf, br-madb; epic br-dffz) bring a project to fully set up on this machine, in one command. `NAME|URL`: a URL (anything with `://`, `user@host:`, a leading `/` `.` `~`, or ending `.git`) is the remote to clone, same as `--remote`; a name is the project (default `--project`, else the remote's last path segment, else the clone's directory name). The clone is `--repo`, `--root` if it is already a clone, the running daemon's for NAME, a clone an earlier run made at the proposed place, or, with no remote, the current directory. Fixed order of steps, each with a check (reads the real state, nothing stored) and an apply (calls the existing command's code, never a copy): `clone` (`git clone`; done when a clone exists with a matching `origin`; the remote is checked reachable first; no remote and no clone is `blocked`: make an empty repo and pass its URL; setup never creates one), `init` (`bridle daemon init`'s scaffold and workflow files, committed; done when `.bridle/config.toml` exists and is committed; files made but not committed, after a failed commit, are `todo` and the next run commits them without scaffolding again), `register` (`[projects]` entry via `project add`, or `projects sync --apply` when listed; done when `sync` shows no difference on any machine), `state` (`bridle/state` and `owner.toml` name this machine; a new project is left to the daemon's first start; a project owned by or released from another machine is `blocked` with `take-over` as the fix: setup never takes a project over), `service` (`project start`'s unit install and start; done when the unit exists and the daemon answers), `tokens` (`token pair --projects P` for every role but aide, plus the peer tokens, checked with its dry run; a daemon turning the peer-token listing away as human-only counts as accepted, not missing, and a missing token is named by principal, holding machine and project, br-88e4), `mail` (`project start`'s bridge step; `skip` when the machine has mail off or not set up, no `[mail]`, or P is not in `[mail] projects`), `aide token` (`token pair --projects P --roles aide`). The checklist prints first (`ok`, `skip`, `todo`, `blocked`, `unknown`) and ends with `next: <command>`, the existing command that does the first step not done; then the unmet steps are applied in order, stopping at the first failure with its fix and `then run the same command again`. A second run does nothing. A step that cannot be read (a machine or origin unreachable) is `unknown`: not done, and the run exits 1 after applying the rest. `--check` prints the checklist and changes nothing; exit 0 only when every step is `ok` or `skip`, else 1. Questions, asked after the checklist and before anything is written: where the clone goes (only when it is to be cloned and `--root` is not given; proposed `<base>/<name>-work/<name>`, `<base>` the commonest parent of this machine's daemon workspaces, else `~/work`; always shown, Enter takes it, typing a path overrides), main or adopt (only when the project has commits and `init` is unmet, and the clone is not already on `bridle-adopt`; `--main` / `--adopt` answer up front; the default is adopt, rule existing-projects: bridle's files are committed on a new `bridle-adopt` branch with `[branches] integration = "bridle-adopt"`, the project's own branches untouched; `main` commits them on the branch the clone is on; nothing is pushed), and the aide token `[Y/n]` (when that step is unmet; `n` skips it and is remembered as `bridle.setup.aide-token = declined` in the clone's own git config, so the step shows `skip` and is not asked again; `git config --local --unset bridle.setup.aide-token` or `token pair --roles aide` undoes it). `-y` takes every default and prints each. With no terminal and no `-y`, setup lists the unanswered questions and exits 2 having changed nothing. A remote that already has commits is asked main or adopt even when it holds a `.bridle/config.toml` already (only a clone can tell); the answer is then unused. `bridle daemon init`, `projects add`, `project start`, `token pair --projects P` (one project) and `mail install` also end with the same `next:` line, found from the clone in the current directory (or `--repo`, or a running daemon's) and printed only when one is found. Not yet: running setup for a project owned by another machine.
bridle project add NAME [--machine M] [--port N]   register a new project (register only: no repo, no daemon; not `setup`). Writes `NAME = { machine, port }` to this machine's `[projects]` (toml_edit, comments kept), then runs `projects sync --apply` so every machine has it and `[mail] projects` follows. `--machine` defaults to `[machine] name` and must be a key of `[machines]`; no `--port` takes one above the highest port in `[projects]` on any machine (7401 if none). Refuses a name already listed. Ends with `next: bridle project start`
bridle projects sync [--apply]               compare the [machines] and [projects] lists of ~/.bridle/config.toml
                                             here and on every [machines] entry over ssh, print the differences
                                             (exit 1 only if a machine can't be read or written). --apply makes
                                             the others match this machine: adds missing entries, fixes differing
                                             ones, never deletes an entry this machine lacks ("only on X"). Edits
                                             keep comments and other tables; remote writes go to a temp file then rename. It spreads
                                             this machine's [mail] section the same way (key by key, `[machine]`
                                             never), with `projects` derived: `bridle` first, then every [projects]
                                             name; this machine's own file is fixed too with --apply (afzu).
                                             It adds names to `[mail] projects` and never removes one,
                                             on purpose: nothing records which entries were hand-added, so a
                                             project dropped from [projects] stays enrolled until its name is
                                             deleted from `[mail] projects` by hand (br-r8jf).
bridle machine tools-only-check [--repo P]   exit 1, saying why, if the clone is listed in ~/.bridle/config.toml
                                             `[machine] tools_only = [paths]` (~ and $VAR expand); the
                                             launch scripts call it. `bridle daemon serve` refuses there too
bridle machine tools-only-install [--repo P] install pre-commit and pre-push hooks that refuse in a
                                             tools-only clone (`--no-verify` overrides); re-runnable;
                                             moves a hook that isn't bridle's to `<hook>.pre-bridle` (refuses if that
                                             exists); once the clone is no longer listed, re-running removes bridle's
                                             hooks and restores those, keeping both if a different hook appeared (hw6c, ged2)
bridle machine push-check                    hidden: the pre-push hook's helper. Reads git's ref lines on stdin; for a push of the
                                             integration branch, exits 1 unless this machine is the owner in
                                             `owner.toml` (8z7j). `serve` and `bridle workflow sync` install the hook (marked,
                                             idempotent; shares the pre-push script with tools-only; never written
                                             through a symlink or over a hook that isn't bridle's)
bridle workflow spec check [paths...] [--root DIR] [--require-ids]   validates spec files (dirs are searched for
                                             *.md; default `design/specs`, or --root) with the
                                             bridle-spec parser: prints file:line:col: message per
                                             diagnostic and a summary, exit 1 on any error; a
                                             requirement without an id is a warning (an error with
                                             --require-ids); --json prints them as structured output;
                                             local only, no daemon call
bridle workflow spec id [paths...] [--root DIR] [--ledger FILE] [--dry-run]   writes a stable id (`{#r-xxxx}` /
                                             `{#s-xxxx}`) into every requirement and scenario heading
                                             lacking one, in place, touching only those heading lines;
                                             ids are unique across the files processed and never reused
                                             (ledger `<root>/.ids`); idempotent; `--dry-run` prints
                                             the plan and writes nothing; local only, no daemon call
bridle workflow spec export --format gherkin|json [--out DIR] [paths...] [--root DIR] [--scenario ID]... [--task ID]
                                             exports specs for test runners (same path defaults as
                                             `spec check`); gherkin: one <capability>.feature per spec
                                             (Rule per requirement, executable scenarios only, tagged
                                             with their @tags and id, e.g. @s-b310) into --out,
                                             default `.bridle/cache/features/` (gitignored); json: the
                                             whole AST (documented in specs-to-tests.md) on stdout, or
                                             `specs.json` in --out; refuses, printing the diagnostics,
                                             when any spec has errors; `--scenario s-xxxx|r-xxxx`
                                             (repeatable) keeps only those scenarios (an `r-` id keeps
                                             all its scenarios), dropping requirements and specs with
                                             none selected; `--task ID` selects the scenarios in the
                                             task's declared impact (modify, add-under, remove ids;
                                             exits 1 if it declares none) and asks the daemon, else
                                             local only
bridle workflow spec coverage [--root DIR] [--tests DIR ...] [--require-all] [--json]
                                             lists executable scenarios whose id does not appear in
                                             test sources; scans text files (skip binary, node_modules,
                                             target, .git) under --tests directories (default `tests`
                                             and `test` if present) for the token 's-' plus hex ids
                                             of scenarios; outputs counts (executable, bound, unbound)
                                             and the unbound list as 'file:line: s-id title'; exits 1
                                             with --require-all if any unbound (default exit 0); local
                                             only, no daemon call
bridle ticket new "<title>" --kind <kind> [--repos a,b] [--blocked-by ids] [--related ids] [--theme slug] [--slug words] [--body t | --body-file f] [--for-human [--priority P]] [--watcher principal]   mints and, when on the integration branch, commits the file (never pushes; br-gakc), so `ticket ready` works right after (without a body, warns on stderr that the ticket cannot be readied until its ask is written under `## The ask`)
                                             `--watcher` (`external:aide`, `aide`, `human`, an agent; not with
                                             `--from-task`) watches the row in the creator's place, who is then
                                             not a watcher; an unknown name is refused and nothing is filed
                                             `docs/tickets/open/<slug>-<id>.md` (repo root found via git): a
                                             fresh 4-character ID unique across `open/` and `resolved/`,
                                             frontmatter id, title, kind (required, no default: the task kinds), created (UTC date), created_by (the calling principal, optional; omitted when no daemon answers), repos (default: the
                                             project name), theme (optional), changes, specs, blocked_by, related, tasks, and an empty
                                             `## The ask`; creates the folders if missing; prints the path.
                                             `--body`/`--body-file` (`-` = stdin) write the ask into the stub. Also files the ticket's
                                             row (needs a daemon; every ticket has one, same id `br-<id>`,
                                             `pending`, `tasks:` set), so `ticket task` and `--no-task` are gone.
                                             Kinds add `fix` (the change that fixes a `bug` report), `epic` (a large
                                             initiative, children via `parent`) and `docs`; `feature`, `fix`, `docs`,
                                             `chore` and `arch-revision` are the change kinds (`TaskKind::is_change`).
                                             No `idea` kind. The new ticket's id is never a task's id either
                                             (one id space). `--project X` from another project's clone
                                             is refused (the file would land there); a refused mint
                                             (the daemon said no) removes the file it wrote (br-mggk)
bridle ticket new ... --version 2 [--stages design,specs,tasks] [--review proposal,specs] [--claim]   a version 2 ticket (default 1): `version: 2`, a `stages:` block (proposal always; `requires` filled from OpenSpec's graph) and a proposal section; `--claim` writes `claimed_by: <filer>` in the frontmatter (no row claim: the row stays `pending`). See [[docs/design/stages]]. `ticket check` validates `stages:` on version 2 only; `ticket resolve` moves the stage folder; `ticket show` prints stage states; `ticket ready` refuses a version 2 ticket until it is prepared (the daemon opens it)
bridle ticket stage-done <id> <stage>   marks a stage of a version 2 ticket written (the proposal section or `design.md`/`specs.md`/`tasks.md` must exist and say something; a stage whose requirements are not done is refused); ends the writer's claim, sets `claimed_by: human` while a stage waits for signature. From a designer's `bridle/*` worktree it commits the marks and has the daemon check and merge the branch to main first (br-upxq). See [[docs/design/stages]]
bridle ticket approve <id> <stage> [--comment T | --comment-file F]   with a comment, the text is also recorded as the human's, via the caller (advisor, aide, orchestrator, product manager; others refused). Signs a `review: human` stage that is written: `signed:` list, and a thread note "signed by human [via <caller>] at <time>" (the caller is the token's principal)
bridle ticket changes <id> <stage> [text]   sends a written stage back: unwritten, unclaimed, the text on the thread (recorded as the human's, via the caller, when an agent runs it)
bridle ticket restage <id> <stage>   puts a stage back for bridle (unwritten, unclaimed); refused for a signed stage (use `changes`)
bridle ticket new --from-task <task-id> [--kind k] [title]   as `ticket new`, from an existing task (needs a daemon):
                                             title and kind default to the task's; the ticket takes the
                                             task's id, or a fresh one when the task's tail has a character
                                             the ticket alphabet lacks (old hex ids with 0/1) or a ticket has
                                             it; either way the ticket's `tasks:` lists the task and the
                                             task's `ticket` field is set to the ticket's id.
                                             Refused when the row's `ticket` already has a file
                                             (re-linking would orphan the row; br-mggk)
bridle ticket ready <id>                     marks the ticket's row ready (`pending` -> `open`; the PM plans only open
                                             rows). Bugs, fixes and self-evident tickets are readied without asking the
                                             human; the rest wait for them (rule `ready-without-asking`). Refuses an
                                             empty `## The ask` and a ticket file not in the tip of the local integration branch
                                             (`[branches] integration`, default `main`; br-y7kt)
                                             (commit it first; k7tm's race fix); needs a daemon; prints the task id. A ticket
                                             file with no row gets one filed from its title and kind; a pending row is
                                             preferred and dropped rows are skipped (w8jm)
bridle ticket resolve <id>                   stamps `resolved: <UTC date-time>` into the frontmatter and moves
                                             the ticket from `open/` to `resolved/` (a plain move: committing
                                             is the caller's); errors on an unknown or ambiguous id; doesn't
                                             touch the task. Both are local file work, no daemon start-up.
                                             Integrating (`ticket done`, `land`) does this itself: the daemon
                                             resolves the file and commits it on the integration branch
                                             (`Ticket <id>: resolved`, local only) and notes it on the thread;
                                             no file or already resolved is a no-op (br-ggnp). `ticket check`
                                             warns of an integrated ticket whose file is still in `open/`
bridle ticket set <id> <field> <value>       (commits on the integration branch) edits one frontmatter field of an open or resolved ticket: `title`,
                                             `kind` (any time; independent of its tasks' kinds), `theme` (a slug), `parent` (one id, bare or `<prefix>-<id>`), `review` (version 2 only: a comma list of the ticket's stages that need the human's signature, as `ticket new --review`; it replaces the set, empty clears it; a stage the ticket does not list is refused naming the valid ones, and so is changing a stage already signed), or a list field (`repos`, `changes`, `specs`, `blocked_by`, `related`) given
                                             comma-separated (empty clears it); `blocked_by`, `related` and `parent` references are written project-qualified (`br-k7tm`; a bare id is expanded, ambiguous or unknown ones are refused listing candidates); a `<id>` argument may be bare or qualified, but one qualified with another project's prefix is refused; the old names (`needs`, `see`) map to the new; refuses `id`, `created`, `resolved`
                                             (and their old names `opened`, `closed`) and unknown fields. Local file work
bridle ticket check [--quiet]                checks every ticket in `docs/tickets/{open,resolved}`: all of id,
                                             title, created, repos, changes, specs, blocked_by, related present; `resolved`
                                             present under `resolved/` and only there; the id matches the file
                                             name's tail and is unique; `blocked_by`/`related` name existing tickets (id or
                                             full stem); `theme` is a slug and `parent` a well-formed id; the old field names are read too (new wins; both present warns); `[[stem|text]]` links outside code fences point at a file
                                             (stem anywhere under `docs/`, or a path from the repo root or
                                             `docs/`); `kind` is a task kind; `tasks` and the tasks' `ticket` fields agree (task side checked only
                                             when the daemon is up; a missing `kind`/`tasks` is a warning for now, see
                                             `MISSING_KIND_OR_LINK_IS_ERROR` in `ticket.rs`). Problems go to stderr, one per line, exit 1; `--quiet`
                                             prints nothing when clean. Local, no daemon
bridle ticket submit -k <kind> <title> [--body S | --body-file F|-] [--watcher principal]
                                              `--watcher` as for `ticket new`, a principal of the daemon the task
                                              is filed on (the target's, with `--project`).
                                              files a `pending` task on the project's daemon (any principal with a token,
                                              visitors included; no ticket file) and prints its id. The body starts
                                              `submitted by <principal>`; the project manager (else the orchestrator)
                                              gets one inbox message. Dropping it with a reason tells the submitter.
                                              With `$BRIDLE_URL` set, a typed `--project` for another project goes to
                                              that project's daemon, else (an agent, which has no token for it) is
                                              forwarded by the caller's own daemon with its peer token; the task there
                                              records `submitted by <principal>@<own project>` and a drop's reason
                                              comes back. Unreachable, unpaired or older target: an error, nothing
                                              filed anywhere, not queued. It never files on the URL's.
bridle workflow goals list [--root DIR] [--priority P] [--stance S]   lists goals (docs/design/goals-tier.md) from
                                             `*.md` under --root (default `design/goals`): id, firmness,
                                             priority, stance, title per line; the stance is defaulted from
                                             the priority when not written; --json prints the goals and
                                             diagnostics; diagnostics go to stderr as file:line:col: message
                                             (an unaddressed goal without a why is a warning); exit 1 on
                                             any error; local only, no daemon call
bridle workflow goals propose <goal-id> --change KEY=VALUE --why TEXT [--goals-root DIR]  creates a task proposing a change to the goal's
                                             firmness, priority, or stance (repeatable --change;
                                             daemon call); validates that the goal exists
bridle workflow spec import openspec [--from DIR] [--to DIR] [--dry-run]   moves each `<from>/<cap>/spec.md`
                                             (default `openspec/specs`) to `<to>/<cap>.md` (default
                                             `design/specs`) with `git mv` (plain rename if untracked),
                                             then assigns ids as `spec id` does; parses first and
                                             changes nothing on any error or existing target;
                                             `.feature` files, changes, config left in place;
                                             idempotent; local only, no daemon call
bridle orchestrator prime orchestrator                   fresh session's opening context: role prompt, current
                                             state, startup steps; local only, no daemon call
bridle orchestrator prime advisor                        the advisor role file (workflow, then .bridle/roles/advisor.md); local
bridle orchestrator prime aide                        the aide role file (workflow, then .bridle/roles/aide.md); local
bridle session list [--all-projects]       the running external sessions (the `session` lines of `bridle status`): project, session, machine, context, uptime, last activity; --all-projects as for `agent list`; `--json` is the session array (one project) or `[{project, items, error}]`
bridle session orchestrator [claude args]   start the orchestrator's claude session from any directory: lean
                                             settings, names orch-<project>[-<BRIDLE_SESSION_SUFFIX>], pane tag,
                                             pid/exit files; project per Project resolution (no default); refuses under a bridle
                                             agent (unless BRIDLE_LAUNCHER_TEST=1) and in a tools-only clone, and when
                                             `orchestrator.pid` names a live process with the recorded start (pid file untouched)
                                             (all `bridle session` roles also merge the workflow layers' hooks into
                                             --settings, e.g. base's prompt time stamp; workflow-layers.md; they also set
                                             autoMode.environment: `$defaults`, a derived workspace line, then `[auto_mode]
                                             environment` lines: trust lines from ~/.bridle/config.toml only, and from
                                             the project's .bridle/config.toml only lines starting `Sensitive:` or
                                             `Prod host:`, others are dropped; never writes ~/.claude/settings.json)
bridle session advisor [name] [claude args] same for the advisor (advisor[-<name>]-<project>): lean
                                             settings, pane tag (advisor or advisor-<name>), sets BRIDLE_ADVISOR_NAME;
                                             refuses
                                             (and names pid, pane, machine and `bridle session restart <identity>`)
                                             when a session of that identity is registered with a live process in
                                             the project; a registered one whose process is gone does not block
bridle session aide [claude args]         start the aide session (aide-<project>): lean settings, pane tag
                                             `aide`, BRIDLE_AS=aide so it signs `external:aide` (token under
                                             [aide]). It talks with the human about the running system; the
                                             orchestrator reaches the human only by messaging it. Not registered
                                             with the daemon; refuses while focus hours are locked, and while a live
                                             `aide` session is registered (as for the advisor)
bridle advisor start <name> [--brief TEXT|@FILE]   send the brief to external:advisor as "For advisor <name>: ...", then run
                                             `bridle session advisor <name>` in a tmux pane: a split of the pane tagged
                                             @bridle=orchestrator, else a new window (`[tmux] advisor_pane = "split"|"window"`
                                             in ~/.bridle/config.toml). Outside tmux prints the command, exit 0. Orchestrator
                                             and human only (refuses under BRIDLE_AGENT_ID)
bridle orchestrator prime prototyper         the prototyper role file, then the project's .bridle/roles/prototyper.md
bridle orchestrator prime designer           the designer role file, then the project's .bridle/roles/designer.md
bridle orchestrator prime document-reviewer  the document-reviewer role file, then the project's .bridle/roles/document-reviewer.md
bridle orchestrator prime worker|planner [--component ID ...] [--task ID]   the role's rules, facts, guides, plus named components' scope; --task is worker only
# q8cs (22ab step 7): every `bridle task <x>` below also runs as `bridle ticket <x>`, for the row
# commands the ticket group did not already have (list, edit, plan, priority, kind, drop, done, summary,
# reopen, hot-fix-urgent-override, watch, unwatch, search, claim, release, queue, land, conflict, impact), with the
# same handler, flags and `--json` output. `bridle task` is a hidden alias kept one release (step 10
# removes it). Where both groups have the name (new, ready, comment, ask, answer, show) the two stay
# different: `ticket` works on the file, `task` on the row alone. JSON fields and event names say "task" until step 9.
bridle task new    <title> -k/--kind KIND [--body TEXT | --body-file FILE] [--component ID ...] [--size S|M|L] [--for-human] [--priority critical|urgent|high|normal|low] [--from TASK]
bridle task show   <id>
bridle task plan   <id>                                                 open or reopened -> planned: ready to build, claimable once unblocked
bridle task priority <id> critical|urgent|high|normal|low  change the priority; who and when go in the thread and a `task.priority` event
bridle task kind <id> <kind>             change the kind, only while `pending` or `open` (refused planned, claimed, dropped, integrated, reopened); who and when go in the thread and a `task.kind` event
bridle task edit   <id> [--title TEXT] [--body TEXT | --body-file FILE] [--component ID ... | --no-component] [--size S|M|L|none]
bridle ticket list   [--claimed-by WHO] [--component ID] [-k KIND]             WHO: me|human|<agent name>|<principal id>; unclaimed tasks have no claimant to match
bridle task search <words...>                                      search for tasks by words in title/body/summary (case-insensitive substring match, all words must match); includes done and dropped tasks
bridle task drop   <id> --reason TEXT
                                                                        incidents are `-k incident` tasks (`task list -k incident` lists them); plan/done/drop/reopen of one is orchestrator/human only, and `plan` sends the notice to every agent; see agent-host/incidents.md
bridle task done   <id> [--commit SHA] [--branch NAME] [--resolution TEXT]  -> integrated; `--commit` is required unless the human claimed the task (a to-do) or the task is an incident (`--resolution` goes in its thread and the "resolved" note); records the sha (and branch) on the task and in the thread; with --branch removes the branch's agents, worktree and branch, but keeps an agent that still holds other work (uncommitted changes, another unmerged branch, another claimed task, a background job) and says why in the thread; warns if no summary
bridle ticket impact set  <task> [--modify ID].. [--add-under ID].. [--remove ID].. [--files GLOB..]  declares the task's impact, replacing any earlier one; only a pending/open/planned/claimed task; ids checked by shape (r-/s-/g-/a- + hex) only
bridle ticket impact check [--specs DIR]                                overlaps between in-flight tasks' declared impact, plus merge probes of claimed tasks' branches (`--json`: `{overlaps:[{level,tasks,kind,key}]}`); exit 1 if any is a conflict; see impact-and-conflicts.md
bridle push                                                                                 push the integration branch to origin (human, orchestrator, managers); on failure record a `push.failed` event, message the orchestrator and the human, exit 1
bridle push-branch [BRANCH]                                                                  workers: push your own `bridle/<name>` branch to origin from your worktree; never forces; refuses options, refspecs, other branches and the integration branch
bridle ticket land <task> [--branch B] [--check-cmd CMD] [--checked-commit SHA]              the integrator (`--branch` defaults to the ticket's built or claimed branch, else its last recorded one): squash the branch into one commit (`<task id>: <title>`, the summary as body, `Task:`/`Branch:` trailers) in the integration worktree, run `[integration] check` after `[worktrees] setup` in that worktree (skipped, with a note, only when the integration branch is an ancestor of the branch tip and the tip is `--checked-commit`, the commit the worker reported a green check on; otherwise it runs and the note says why), refuse (br-ubjd) a branch whose diff adds no line under `## Unreleased` in CHANGELOG.md, under one of `### Added`/`### Changed`/`### Fixed`/`### Internal` (`## Unreleased` collects unreleased changes; the release step, at a release cut or right after each landing for release-per-landing projects, renames it to `## <version> - <date>` and leaves a fresh empty `## Unreleased`; the land check itself is unchanged) (exempt: question/research/explore/incident tickets and changes confined to `docs/tickets/`; deferred, YAGNI: a merge driver for CHANGELOG conflicts), fail if the nextest test count is outside the sane band around the last full run (`<workspace>/last-full-test-count`), fast-forward the integration branch (guarded), mark the task done; any failure lands nothing (exit 1); never pushes
bridle probe <task-or-agent> | --branch B                       `git merge-tree` of the branch into the integration branch, no working-tree change (`--json`: `{branch,against,outcome,paths}`); exit 1 on a conflict; needs git 2.38
bridle port alloc [--pid N] [--label L]                         allocate a free port from `[ports] range` (not reserved, allocated or listening); prints it (`--json`: the allocation); recorded against you and your claimed task
bridle port release <port>                                      free a port
bridle port list                                                allocated ports (`--json`: array of `{port,agent,task,pid,label,allocated_at}`)
bridle task conflict list                                            conflicts opened by `impact check`, open first (`--json`: array of `{id,tasks,kind,key,state,resolution,opened_at,resolved_at}`)
bridle task conflict resolve <C12> --compatible <reason> | --order A,B | --merge-into <task>   record the outcome (exactly one flag); `--order` adds an `A blocks B` edge; A, B and the task must be the conflict's two tasks; a resolved conflict can't be resolved again
bridle ticket impact show <task>                                         prints the declared impact (`--json`: the impact object)
bridle ticket summary <id> --text TEXT | --file FILE                    records how it was implemented; `-` reads stdin; replaces an earlier summary
bridle task reopen <id>
bridle task watch <id> · unwatch <id>                               add/remove yourself as a watcher (`task show` lists them; the creator and claimer are added automatically); with `--project <p>` for a task on another project's daemon it is registered there through your own daemon and the updates come back as messages
bridle task hot-fix-urgent-override <id> --reason TEXT                skip the settle period, the only way (recorded); human, or orchestrator/PM when the human asks for it
bridle ticket comment <id> [TEXT | --text-file FILE] [--notify AGENT]  plain comment on the task's thread; tells the watchers and the claimant (not the author); no effect on readiness; `@role`/`@agent` in the text sends that recipient one message instead of the watcher notice (`\@name` escapes; an unknown name is reported to the author); `@project:role` or `@prefix:role` (also `@project:external:role`) goes to that project's role through the outbox; the same mentions in a document comment sent for review (`doc_watch`) tell the same way, once per newly sent comment (br-4cgx)
```

- **`--name N`** on `spawn`: a name that is a role name or starts with `<role>-` (or `pm`,
  `pm-...`) is reserved; only the human, the orchestrator and the daemon may create it, anyone
  else gets "name N is reserved for the R role; spawn it as R"
  ([[docs/design/agent-host/principals|principals.md]]). Resume and renew are unaffected.
- **`--allow-tool TOOL`** on `spawn` (repeatable) grants a tool beyond the
  role's `allowed_tools` for this one spawn only — no config or role change,
  and it never touches `disallowed_tools`. A bare built-in tool name the role's
  `--tools` set leaves out (e.g. `WebSearch` on a worker) is refused, "WebSearch
  isn't in the worker role's tool set; use the researcher role": it would be
  permitted but never offered, and widening a role's tool set is the role
  file's call (br-a9g2). Patterns like `Bash(git *)` are not checked
  ([[docs/design/agent-host/roles-and-config#Per-spawn tool overrides|roles-and-config.md]]).
- **`--env KEY=VALUE`** on `spawn` (repeatable) sets an environment variable
  in this one spawn's process only, e.g. a secret — no config or role
  change, not carried by a later spawn or `resume`, and never logged or
  returned by read endpoints
  ([[docs/design/agent-host/roles-and-config#Per-spawn secrets|roles-and-config.md]]).
- **`--ignore-budget`** on `spawn`/`resume` skips the budget governor's
  holding/paused refusal for that one call (`renew` never waits on a hold: it
  replaces a session rather than adding load, so the flag is accepted and ignored)
  ([[docs/design/usage-and-budget#Resuming|the escape hatch]]).
- **`budget hold`/`release`** apply to the current daemon only; see
  [[docs/design/usage-and-budget#The human's hold|the human's hold]] for the
  cross-daemon gap.

- **`budget`** prints the applied `five_hour` thresholds with their source
  (override / schedule period / default), the current period's span, the next
  schedule change, a `why` line per non-normal window, and each window's
  status (when not `allowed`) and reading age, marked `(stale)` past
  the slid `max_staleness` (up to 6x while usage is low; usage-and-budget.md). `--schedule` prints the whole resolved schedule instead.
  Text times are local machine time; `--json` keeps UTC/ISO 8601
  ([[docs/design/usage-and-budget#Seeing what applies|details]]).

- **`send`**: an empty or whitespace-only text is refused (by the CLI, and by the daemon
  with 400), here and in `task comment`. When given `--text-file FILE` or `--prompt-file FILE`, pass `-`
  as the filename to read from stdin instead. This avoids passing backticks and
  other shell metacharacters as command-line arguments, which can trigger
  permission denials in Claude Code. Example: `echo "message" | bridle send w1 --text-file -`.
  `role:NAME` fans the message out to every live agent currently holding that
  role — one delivered message per matching agent, same as sending to each
  individually; `external:advisor/<name>` (`@machine` allowed) addresses one advisor session: if
  it isn't running the message still waits in the name's own inbox for its next session, and `send`
  adds "<name> isn't running; waiting in its inbox on <project>". With `@machine` it is sent on to
  that advisor's own daemon, or fails, or is noted as left in a shared inbox
  (`docs/design/agent-host/messages.md`, br-rvhn); `bridle send` prints one `sent <id> -> <to>` line per recipient.
  A role with no live agents is an error, same as an unknown agent name. `external:aide` on a daemon
  with no aide is the same not_found, but the error names the fallback: `bridle send human`, or a
  `--for-human` ticket (`bridle send human` needs no aide).
  **Addresses** (docs/design/agent-addressing.md, br-yrd3): `<name>@<project>`, or a bare name on
  your own project; `external:` and `agent:` are accepted and never needed. `send`, `agent status`,
  `message list --for`, `ticket ask --to` and `--watcher` take it. For `send`, `agent status` and
  `message list` it is `--project <project>`, and naming two different projects is an error; for
  `ask --to` and `--watcher`, `--project` picks the ticket's daemon and the address picks the
  recipient's. The daemon routes what the CLI can't place (an agent can't read the machine
  config). Refusals: no such project; `system`; `orchestrator@` a local project that isn't the
  machine's home; a project with no route; a bare name nobody here reads but that wrote from
  another project ("did you mean"); and an old `<name>@<machine>`, which is delivered only when it
  means one session (the output says what to send to next time) and otherwise lists them.
  `--project <other>` naming a different daemon than the sender's own, with no direct token for it on
  this machine (3haz; with `$BRIDLE_AS`'s credential for <other> and its daemon in this machine's registry
  the send goes straight to that daemon, 2msq; `--url` with `--project` picks the daemon and names the token): the CLI hands the message to
  the sender's own daemon (the cwd's, or `$BRIDLE_URL`'s), which queues it in its outbox and waits up to 3 s for the first try and prints
  its outcome: `delivered o-0007 for <project> -> <to>`, `queued ...; not delivered yet (<why>), retrying`,
  or (refused for good, exit 1) the reason; it keeps retrying a queued one (principals.md, "Mail between
  daemons"). It never writes to the other daemon, and succeeds while that daemon is down. The
  recipient is named as on the other daemon; `--task` isn't supported that way yet. With no own
  daemon to hand it to, the old direct send to `--project` applies. The own daemon's project is the
  cwd workspace's; a daemon found by `$BRIDLE_URL` is asked (`status`), and one that can't say counts as
  the same project, so an agent's own `$BRIDLE_URL` + `$BRIDLE_PROJECT` sends locally, `--task` too (x56y).
  `--task <id>` (and `bridle ticket comment <id> --notify <agent>`, the same call) writes the text as a comment on the task's thread and sends the recipient `<id>: comment added` plus its first line; an unknown task is an error and nothing is sent.

- **`task new/edit/comment`**: when given `--body-file FILE` or `--text-file FILE`, pass `-`
  as the filename to read from stdin instead. This avoids passing backticks and
  other shell metacharacters as command-line arguments, which can trigger
  permission denials in Claude Code. Example: `cat long-body.txt | bridle task new "title" -k feature --body-file -`.
  `--body-file` is mutually exclusive with `--body`; `--text-file` is mutually exclusive with the positional `TEXT` argument.

- **`rebuild`** is `TicketManager::rebuild_from_state_branch` (docs/design/storage.md,
  "Rebuild"): the migration path for a fresh clone with no `bridle.db` — clone the repo,
  start the daemon, `bridle daemon rebuild`. `--from-origin` first fetches `origin/bridle/state`
  (`POST /v1/rebuild?from_origin=true`; fast-forward only, never overwrites a local branch with
  state of its own, and says what it did). Human-only; refuses (409) rather than overwrites if
  the database already has any tasks, edges or open questions. Claims are never
  reconstructed — they're SQLite-only, with no state-branch counterpart, so any in-flight
  claim is simply lost, which is correct here, not a gap.
- **Landing record.** `task done --commit SHA [--branch NAME]` stores `commit` and `branch` on
  the task; `task summary <id>` stores a short implementation summary (any state; a second call
  replaces it). `task show` prints the creator (`created by`; `unknown` for an old task whose creator was never recorded), and prints branch, commit and summary together, so a task id leads to
  `git show --stat <commit>`. `task done` warns on stderr, but succeeds, when no summary exists.
  With `--branch`, `task done` also cleans up in the daemon: it refuses (409) unless `--commit` is
  reachable from the integration branch, then removes every agent on that branch (stopping running
  ones, forced), their worktree and the branch (`-D`; a squashed branch isn't an ancestor), and
  notes what it removed on the task's thread. A failed removal is noted, not fatal. `bridle status`
  lists stopped agents whose branch has already landed (at least one commit of its own reached
  `HEAD`; an empty branch is no work) so leftovers show up, leaving out agents stopped by a daemon
  shutdown, which are due a resume.
- **Human to-dos.** A to-do is a normal ticket (cy4q). `ticket new "<title>" -k KIND --for-human
  [--priority P] [--body ...]` writes the ticket file, creates its row `planned` and claimed by
  the `human` principal in one step, and sends the human one inbox message naming it; the caller
  commits the file, as for any `ticket new`. The human finishes it with `ticket done <id>` (no
  `--commit`); `ticket list --claimed-by human` lists the open ones. The hidden `task new
  --for-human` alias makes a ticket too. Migration `0005` gives the older ticketless to-dos a stub. By convention the title starts `[at restart]` or `[at next reboot]` when it
  must wait for one; nothing parses it. See coordination.md, "Human to-dos".
- **`task new --from <task>`** makes the new task a split of an existing one: it records the
  task as its `parent`, inherits the parent's watchers (you are still added), and the parent's
  thread gets a note naming the new task. An unknown parent is refused before anything is made.
  The link is same-daemon only: a parent on another project's daemon is not reachable (cy2v, 3haz).
- **`--priority critical|urgent|high|normal|low`** on `task new` (default normal) and `task priority <id> <p>`
  set the priority. `task list` and `task show` display it, and `task list` sorts by it,
  highest first. At `high` and above the most recently set goes first (so a newer urgent thing
  outranks older ones at its level, and an agent putting things "at the top" is outranked by
  the next one to do so); at `normal` and `low` it is oldest first. The order is one function
  (`sort_by_priority` in bridle-api) shared by the CLI and the gateway's to-do list, so `task list --claimed-by human` is the human's ranked
  list. `task drop --reason` on a to-do the human holds also sends the human an inbox note
  with the reason.
- **A task's `ticket`** (the ticket it was made from) is a task field, shown by `task show` as
  `ticket` and in the JSON; `ticket check` reads it. `task edit` never touches it (the body is
  free text). Old tasks that had an `original id: <ticket>` first body line are migrated at daemon
  start (docs/design/storage.md).
- **`--body`/`--body-file` on `ticket edit`** set the row's body, never a file under
  `docs/tickets/`. They are for a ticket with no file. When the ticket has one (found by id in
  `docs/tickets/open` or `resolved`, or named by the body's first line) the daemon refuses the
  whole edit and names the file: edit and commit it (br-v4rj). `ticket new --from-task`, which
  sets `ticket` in the same request, still writes the pointer.
- **`--size S|M|L|none`** on `task new`/`task edit` sets the task's optional estimated size
  (case-insensitive), so small tasks can be picked when budget runs short. `--size none`
  on `task edit` clears the task's size. It's informational: nothing selects on it and the
  queue's order stays PM-owned. `task show` prints it when set; `task list`, `queue` and
  `ready` rows have a SIZE column (`-` when unset).
- **`--component ID`** (docs/design/components.md) scopes a task or spawn to a
  `[components.<id>]`. `task new`/`task edit`/`spawn` reject an unknown id (the
  daemon checks it against its config); repeats collapse. `task edit --component`
  replaces the list, `--no-component` clears it (repo-wide). `task new` with none
  given prints a one-line reminder on stderr, only in a project that defines
  components (read from `.bridle/config.toml` in the cwd), and never refuses.
  `task list --component X` matches tasks naming `X` or any descendant of it
  (naming a child implies its ancestors), and combines with `--claimed-by`.
  `task show` prints the list. `spawn` without `--component` defaults to the list
  of a task the spawner has claimed, else none. The daemon stores the list on the
  agent (`agents.components`, shown by `show`) and sets `BRIDLE_COMPONENTS`
  (comma-separated) in its process env, also on `resume`/`renew`.
- **`task list --claimed-by`** filters on the task's current claimant
  (`Task::claimed_by`, docs/design/storage.md). `me` resolves to the calling
  principal's own id, the same as `--to me` on `send`/`inbox`; anything else
  is looked up as an agent name first, then matched against `claimed_by`
  verbatim, so a full principal id (`agent:w1`, `human`) works too. A task
  with no claim never matches any filter value.
- **Discovery** of the daemon, and **which token** the CLI uses (including `$BRIDLE_AS` and `~/.bridle/credentials.toml`), are in
  [[docs/design/agent-host/daemon#Workspace layout|workspace layout]] and
  [[docs/design/agent-host/principals#How the CLI picks a token|principals]].
  `--project` also reads `$BRIDLE_PROJECT`, including for `serve`, where it
  names the project being served.
- **Projects on other machines** (k7mw): `~/.bridle/config.toml`, the same on every box and
  trusted (no probing), names this machine (`[machine] name = "mbp"`, a key of `[machines]`),
  the host to reach each machine by (`[machines] nuc = "nuc"`) and where each project lives
  (`[projects] meta-notes = { machine = "nuc", port = 7402 }`). `--project`/`$BRIDLE_PROJECT`
  naming a project on another machine goes to `http://<host>:<port>` and takes its token from
  `[principal.<machine>]` in `credentials.toml` (the plain human, with no `$BRIDLE_AS`, falls
  back to `[human.<machine>]`); a project on this machine, or not listed, uses
  the local registry as before. A listed project with no `[machine] name` is an error. Types:
  `bridle_api::machines`.
- **Exit codes**: 0 ok, 1 error, 2 usage error, 3 daemon unreachable (every
  discovery failure, including an unknown `--project`), 4 `wait` timed out, 5 an `agent wake` was superseded by a newer wait from the same session or stopped with `--stop`, 6 a waiter
  (`agent wake`, `orchestrator wait-for-wake`) was ended because the daemon is restarting or shutting
  down: the reason is on stderr; re-arm once it is back (`--json` still prints the wake on stdout).
- **`wait <task> [--until <state>] [--or-message] [--timeout <secs>]`** blocks on the SSE
  event stream (no polling) until the task's next state change, or until it is in
  `--until` (returning at once if it already is). `--or-message` also returns on a message to
  the caller, including one already unread. `--timeout` exits 4. Prints one line
  (`<task> is <state>` / `message <id> arrived`); `--json` prints `{result: state|message|timeout,
  task, state, message}`. Meant to run as a background Bash so the caller is woken.
- **`logs`** renders the transcript's output lines; `--raw` prints every line
  verbatim. Without `--since` it shows the latest lines (tail), not the
  oldest; give `--since` to page forward from a line number instead.
  `--follow` polls once a second.
- **`events`** without `--follow` returns the most recent 500 matching
  events, oldest first; give `--since` to page forward from a cursor instead. `--message` and
  `--to` match `message.*` events by message id and by the message's recipient (looked up in the
  messages table, so events from before the `to` field existed match too); `--follow` ignores them.
  `--follow` streams over SSE, filtering agent and kind on the client, and
  starts at the tail unless given `--since` (or resuming after a
  reconnect), in which case it backfills from that cursor first.
- **`daemons`** hits every registered daemon's unauthenticated `GET /v1/health`
  concurrently, with a ~1 s timeout each, to show non-terminal agent counts
  without a cross-daemon token. A daemon that doesn't answer in time (dead,
  slow, unreachable) shows `?` (`null` under `--json`) instead of blocking on
  it.
- **`usage cost audit`** is local and static: no daemon call, just `.bridle/config.toml` and
  `.bridle/cost-baseline.json` read from the current directory. It measures each role's
  rendered system-prompt file (the part meant to be identical across agents of a role,
  `stable_system_prompt`) from a fresh render, and reports it next to the committed
  baseline. The other categories the design names (prime, skill descriptions, MCP tool
  schemas, hook boilerplate) aren't measured yet because they don't exist in bridle
  today; see `bridle_daemon::cost_audit`. Without `--check` it only reports; with it,
  exit 1 if any role grew more than
  `bridle_daemon::cost_audit::GROWTH_THRESHOLD_PERCENT` over baseline.
- **`workflow rules explain`/`diff`** are local and static, like `cost audit`: no daemon
  call, just `.bridle/config.toml` and the layer directories it points at, read from
  the current directory ([[docs/design/workflow-layers|workflow layers]],
  `bridle_daemon::rules`). The same resolution (L1-L3, no components) goes into every
  daemon-spawned agent's system prompt as `## Workflow rules`
  ([[docs/design/agent-host/roles-and-config|roles and config]]), so what `explain` reports is
  what a spawned agent is told. They resolve L1 base, L2 packs and L3 project rule layers
  by id, later layers winning unless an earlier one marks the id `locked: true`; a
  layer that redefines an id must give an `override` kind (`replace`, `append` or
  `disable`) — silent redefinition is an error, and `disable` requires a `reason`.
  L0 core has no file-backed layer yet (nothing in the binary defines rules that way
  today). `--component <id>` appends that component's chain (`[components.*]` in config,
  rules in `.bridle/components/<id>/rules`, root-most ancestor first) after L3, resolved
  on its own ([[docs/design/components|components]]); an unknown id is an error, and
  without the flag output is unchanged. `diff --component <id>` prints what each
  component layer defines, replaces, appends to or disables instead of the project layer.
  `explain <id>` prints which layer won and the full history of what it shadowed, in
  layer order; `diff --project-layer` prints every rule id the project layer
  (`<repo>/.bridle/rules`) defines, replaces, appends to or disables, relative to the
  base/pack layers below it — the flag is `--project-layer`, not `--project` as
  workflow-layers.md's own example reads, because `--project` is already the global
  flag that selects a daemon by project name and clap can't have both share that name
  with different value types. The L1 base and L2 pack layers come from the top-level
  `workflow = "path"` (relative paths resolve against the repo root; the machine config's
  `workflow` wins, roles-and-config.md) and `packs = ["name", ...]` in `.bridle/config.toml` (or, with no `workflow`, the copy `bridle daemon init`
  vendored into `.bridle/workflow/`). With none of those, resolution sees only the project layer.
  A `workflow` directory that doesn't exist, or a git url, is an error (`Config::workflow_root`);
  a listed pack whose directory is missing loads as empty (`bridle daemon doctor` flags it).
  Packs read `<workflow>/packs/<name>/rules` in listed order; `workflow/packs/` has `python`,
  `typescript` and `vim`. Bridle's own workflow lives in-repo (`workflow = "workflow"`,
  [[where-bridle-workflow-lives-r2uq|r2uq]]).
- **`sync`** is local and static too, like `rules explain`/`diff`: no daemon call, just
  the layers `bridle_daemon::rules::discover_layers` finds, rendered by
  `bridle_daemon::sync` (docs/design/workflow-layers.md, "Rendering into what the agent
  harness reads"). `CLAUDE.md` gets a small managed block between
  `<!-- bridle:managed:start -->`/`<!-- bridle:managed:end -->` markers, inserted if
  absent and replaced in place otherwise — everything else in the file is untouched
  byte-for-byte. `.claude/skills/bridle-<name>/` and `.claude/agents/<role>.md` are
  fully regenerated every run from each layer's `skills/<name>/` and `agents/<role>.md`
  sources (not committed — gitignore them); a skill's `SKILL.md` is *appended* across
  layers (a project's own `skills/<name>/SKILL.md` reads as an addendum), while every
  other skill file and the whole of an agent file is replaced wholesale by the last
  layer that defines it. `.claude/settings.json`'s `hooks` object is merged from each
  layer's `hooks/<event>.json` (a JSON array of Claude Code hook-config entries for
  that event name); a gitignored sidecar, `.claude/.bridle-sync-hooks.json`, records
  exactly which entries the last sync wrote, so re-syncing (or a layer's hooks
  changing) only ever touches those, never a hook a human added by hand — a
  pre-existing hook entry sync didn't write is always left alone. Renders no L4
  component rules (`bridle orchestrator prime worker --component` prints them; nothing delivers
  them to agents yet, docs/design/components.md), same as `rules explain`/`diff` above. Nothing
  runs `sync` automatically (a `SessionStart` hook is not built): it's a command you run
  yourself, and bridle's own repo doesn't. Its output reaches a spawned agent only through what
  is committed, since agents load only the checked-in `.claude/settings.json`
  (`--setting-sources project`) and `.claude/skills/`, `.claude/agents/` are gitignored. So in
  bridle's repo the skills don't reach agents (the layer hooks do reach spawned agents without it: the daemon
  passes them at spawn, 34bw). `hooks/<event>.json`, and the "later layer wins wholesale" convention
  it and `agents/<role>.md` use, are this command's own convention; `workflow/base/hooks/PreToolUse.json`
  (arch-guard) is the one hook file, and nothing uses `agents/`. Skill sources may reference
  `{{commands.check}}`, substituted with `.bridle/config.toml`'s `[commands] check`
  (default `"just check"`, per-project — e.g. `"make check"`) so a base skill like
  `workflow/base/skills/worker/SKILL.md` doesn't hardcode one project's build tool.
- **`doctor [--repo PATH] [--strict]`**: unknown config sections and keys are warnings (heading
  "config warnings", one line each; text in `docs/design/agent-host/roles-and-config.md`);
  `--strict` makes any warning, these included, exit 1. It runs `git fetch origin` and warns
  "N ahead, M behind" when the integration branch differs from `origin/<integration>` (a failed
  fetch is a warning too; silent with no origin). Local checks on the clone (default: the current directory),
  each printed `ok`/`warn`/`FAIL` with a one-line fix (`--json`: the list). Git repo; the
  integration branch exists (the g3ck failure mode); `.bridle/config.toml` loads (the
  config loader's own error text); files it references exist (role `system_prompt`, `workflow`,
  packs, component `docs`); the machine `~/.bridle/config.toml` (a missing file is fine): each
  `[[focus]]` and `[[budget.schedule]]` block whose end is before its start without `+1d` is a
  failure naming the block and the fix; every role has a prompt (warn); `claude auth status` in doctor's own environment (FAIL, loudly, when not logged in; the fix is per OS: on macOS start the daemon from a local terminal or tmux, not over SSH; on Linux/WSL `claude auth login` as the daemon's user, the login being kept in `~/.claude`; warn if the output can't be read); `.gitignore` covers
  `.bridle/cache/`, `bridle.db` and `daemon.json` (warn); `bridle/state` exists once a
  `bridle.db` does (warn); `[ports]` range sane; on Linux only (warn): the clone is under `/mnt/` (slow, no unix permissions on WSL2), systemd is not PID 1 (`/proc/1/comm`; on WSL2 `systemd=true` is missing from `/etc/wsl.conf`), linger is off while `bridle daemon systemd install` units exist (`sudo loginctl enable-linger <user>`); git >= 2.38; `claude` on PATH; `gh` on PATH
  when `[ci] github` is on. Exits 1 if any check fails. It never fixes anything and does not
  talk to a daemon; a dry `sync` check isn't done because `sync` has no check mode.
- **`init [--repo PATH] [--name N] [--integration BRANCH] [--stack python|typescript]`**:
  scaffolds a project, only what's absent and never overwriting (existing files are listed as
  skipped). `.bridle/config.toml` gets `[branches] integration` (the branch HEAD is on, or
  `--integration`), `workflow` (active only if the repo has `workflow/base/`, else a commented
  stub), `packs = [STACK]` with `--stack`, empty `manager`/`worker` roles (prompts come from
  `workflow` by default), and `[commands]`/`[integration] check` (`just check`, `cargo test`,
  `npm test` or `pytest`, by which of `justfile`/`Cargo.toml`/`package.json`/`pyproject.toml`
  exists; a commented stub if none) plus commented `[worktrees]` `setup`/`copy` stubs.
  `--name` is only a comment: config has no name key. `.gitignore` gets `.bridle/*.db*`,
  `.bridle/daemon.json` and `.bridle/cache/`, and the files `sync` generates into `.claude/`
  (`.claude/skills/bridle-*/`, `.claude/.bridle-sync-hooks.json`), appended if missing. Prints the
  next steps (`sync`, `doctor`, `project start`) and suggests `--stack` from the files it found; it runs none of them and
  asks nothing.
- **`launchd install|uninstall`** (macOS only): writes/removes
  `~/Library/LaunchAgents/dev.bridle.<project>.plist` (project from `--project`, else the repo
  directory name) and prints, but never runs, the `launchctl bootstrap`/`bootout` commands.
  The plist runs the absolute path of the current `bridle` as `--project <name> serve --repo
  <repo> --workspace <workspace>` with `WorkingDirectory` the clone, `RunAtLoad`, `KeepAlive`
  only on a non-zero exit (a deliberate `stop-daemon` stays stopped), output to
  `<workspace>/.bridle/daemon.log`, and `PATH`/`HOME` copied from the caller so `claude` and
  `git` are found. `install` refuses to overwrite without `--force`. Why: a daemon started by
  launchd has no GUI responsible app, so builds under it don't flash Gatekeeper's Verifying
  window (ticket qr8z). Moving a running daemon: `docs/context/launchd-restart-plan.md`.
- **`systemd install`** (Linux only; ticket 4r3k): writes
  `~/.config/systemd/user/bridle-<project>.service` (`$XDG_CONFIG_HOME` honoured) for `--project`,
  or for every project `[projects]` gives `[machine] name`, and prints, but never runs,
  `systemctl --user daemon-reload`, `systemctl --user enable --now <units>` and `sudo loginctl
  enable-linger <user>` (without linger the user manager, so the daemons, waits for a login).
  Each unit runs the absolute path of the current `bridle` as `--project <name> serve --repo
  <dir>/<name> --workspace <dir>` (`<dir>` is `--projects-dir`, default the current directory's
  parent; the clone must exist), `Restart=on-failure` (a deliberate `stop-daemon` stays
  stopped), output appended to `<dir>/.bridle/daemon.log`, `PATH`/`HOME` copied from the caller,
  `WantedBy=default.target`. The port isn't in the unit: `serve` takes it from `[projects]`.
  `RestartPreventExitStatus=78`: `serve` exits 78 (EX_CONFIG) when another machine owns the
  project (`owner.toml`), logging one line, and systemd then leaves it stopped instead of looping.
  Refuses to overwrite without `--force`; units written before 78 existed lack the line, so
  re-run `install --force` to rewrite them.
- **`systemd uninstall --project P`** (Linux only): removes `bridle-<project>.service` and prints
  `systemctl --user disable --now <unit>` and `daemon-reload`, never running them. Named by
  `--project` alone, since after a project moves `[projects]` no longer puts it here. Mirrors
  `launchd uninstall`.
- **Owner refusal exit code**: `bridle serve` exits 78 when the project's owner is another
  machine (until `bridle project take-over` runs there). A launchd plist can't list exit codes, so `launchd install`
  runs `serve` through `/bin/sh -c` that maps 78 to 0, which `KeepAlive/SuccessfulExit=false`
  does not restart (plists from older installs: `launchd install --force`). On a new owner
  run `bridle project take-over` once (it exits), then `bridle project start`; on the
  old machine run `bridle project stop` first (it unloads and disables the units), then uninstall them. Units never carry a take-over flag, so none needs refreshing.
- **`serve --detach`**: [[docs/design/agent-host/daemon#Running it|running the daemon]].
- **`tui`** is a subcommand, not a separate binary, so it shares `bridle`'s discovery,
  token and `--url`/`--project` flags like every other command. It's a thin client of
  `bridle-api`'s `Client`, with four views: an agents list (seeded from `GET
  /v1/agents`, kept live by `agent.state`/`agent.removed` events), a scrolling event
  tail (`events_stream`, which already reconnects on its own — see
  `crates/bridle-api/src/client/mod.rs`), the selected agent's transcript tail (polled
  from `Client::transcript` once a second, same model as `bridle agent logs --follow`), and
  an inbox of unread messages addressed to `me` (polled from `Client::list_messages`
  once a second, same query as `bridle inbox`). `Tab` switches between the four views,
  `j`/`k`/arrow keys scroll the focused one, `q`/`Esc` quits. The inbox view lists unread
  messages then every task's open question (as `bridle inbox` does), a question staying
  until it's answered. `Enter` opens the selected row in full (header and body as
  `bridle inbox show` prints them; opening doesn't mark it read); `q`/`Esc`/`Enter` closes
  it. `d`, on the list or in the opened message, marks a message done (read) without
  replying; questions are answered through the task, so `d` and `r` skip them. `r`, on the list or in the opened message,
  starts composing a reply to the message (simple line editing: insert,
  backspace, left/right, `Enter` to send, `Esc` to cancel); a submitted reply goes out
  via `Client::send` with `reply_to` set and `when: now`, then the original is marked
  read via `Client::mark_read` so it drops out of the unread list. Lives in its own
  crate, `crates/bridle-tui`, split Elm-style: a plain state struct and update function
  with no terminal/ratatui dependency (so it's unit-tested without a terminal),
  rendered by a separate `ui` module.
- **`task`** covers the `pending`/`open`/`planned`/`claimed`/`held`/`built`/`dropped`/`integrated`/`reopened` states
  (docs/design/roles-and-lifecycle.md, Task lifecycle): create (always `pending`; `task ready <id>` opens it), show, edit (title/body,
  never state), list (id/title/kind/state), plan (`open` -> `planned`), drop (a reason is
  required, recorded in the task's thread), done (`--commit` required, recorded in the
  thread; the task becomes `integrated`, which resolves its `blocks` edges and drops it from
  `queue` and `ready`) and reopen (only a dropped or integrated task can be reopened; a version 2 ticket not yet prepared goes back to `pending`, not `reopened`, br-fyww). `done` refuses such a ticket: landing a stage does not finish it.
  Also (stx8): `ticket hold <id> --reason TEXT [--until TEXT]` (`planned` -> `held`; not claimable
  or startable) and `ticket unhold <id>`; `ticket built <id> --branch NAME --commit SHA` (a worker's
  finish: `claimed` -> `built`, releasing the claim; or parked work, `planned` -> `built`, by a
  non-worker); `ticket send-back <id> --reason TEXT` (`built` -> `planned`, keeping the branch).
  `done` takes `built` -> `integrated` (and still `claimed`/`planned`); `drop` works from `held`
  and `built`. Hold, unhold and send-back are for non-workers. `queue` labels a held or built
  ticket `held` or `built` instead of `startable`. Each change is a `task.state` event
  (`from`/`to`) plus a thread note.
  `in_review` and `accepted`, and everything that depends on those, arrive with later
  tasks — see the `Planned` block below.
- **`ticket link <id> <kind> <other> [--rm]`** (br-3v75; replaces `task dep add|rm`, which is
  gone) adds or removes one link (docs/design/coordination.md). `blocked-by`, `parent` and
  `related` edit the ticket's frontmatter (`blocked_by` and `related` lists, one `parent`), written
  project-qualified, without a commit; the daemon reads the files every few seconds and makes the
  `edges` rows match (`blocked_by: [X]` in ticket T is the edge `X blocks T`; `parent: P` is `P
  parent T`; `related: [R]` is `T related R`), so a `blocked_by` blocks the row from being
  ready once it is in the checkout the daemon watches (`docs/tickets` of the project repo). A
  link to an id with no row here (another project's ticket, a typo) makes no edge. `duplicates`
  and `supersedes` are not fields: `ticket link <id> duplicates|supersedes <other>` makes the
  edge on the daemon directly (needs it). Children and "blocks" are computed from the edges,
  never stored on both sides; the `tasks:` list is gone from the frontmatter (a ticket and its
  row share an id). Migration `0004-ticket-links-in-frontmatter` carries existing edges into
  the files.
- **`ticket comment|ask|answer|show <id>`** (br-72t9) are the ticket forms of the thread
  commands. The id finds the row: the row with the ticket's id, else the oldest row whose
  `ticket` names it (a ticket made from an older task); no row is an error. They call the same
  daemon endpoints as `task comment|ask|answer`, which stay (the only forms for a row with no
  ticket, and until the rename, 22ab step 7). `ticket show` prints the ticket file from the
  checkout, then each carrying row's thread, so an older task's thread shows on its ticket.
- **`inbox`** has three forms:
  - Bare `bridle inbox [--all] [--mark-read]` (list, the default) shows every message to
    `me` plus every task's open question: reads `GET /v1/messages` (with `to=me`,
    `unread=true` by default) and `GET /v1/questions`. `--all` drops the `unread` filter
    (shows read messages too); `--mark-read` calls `POST /v1/messages/{id}/read` on each
    message after listing, marking every one read. It also sends `mark_read=true`, which makes
    the daemon mark what it lists read for an agent or external principal (the human's reads
    stay explicit). In JSON mode, returns both messages and
    questions; plain text prints a compact line per message/question.
  - `bridle inbox show <id> [--mark-read]` (show one message in full) fetches a single
    message to `me` by id (a question a delegate answered shows `Answered by:`; the list shows
    "answered by <who>: <first line>", visible with `--all`), prints the full header (from, kind, time, reply-to), the body,
    and the reply command (`Reply with: bridle send --reply-to <id>@<project> "<text>"`, or why there is none; `inbox`, `agent wake` and `message show`/`list` print the same, and every sender as `name@project`, br-rvqg). It
    leaves the human's message unread (reading isn't handling; an agent's or external
    principal's is marked read, via `id=` and `mark_read=true`); `--mark-read` calls
    `POST /v1/messages/{id}/read` after showing it. In JSON mode, returns the message object; plain text returns the
    formatted rendering above. Fails with a 404-like error if the message doesn't exist
    or isn't addressed to `me`.
  - `bridle inbox unread <id>...` calls `POST /v1/messages/{id}/unread` for each id, returning
    a read message to the unread list (JSON: `{"marked_unread": [...]}`).
  - `bridle inbox read <id>... ` (mark read, one or more) calls `POST /v1/messages/{id}/read`
    for each id in turn (the same endpoint `--mark-read` on list uses per message). Accepts
    multiple ids; useful for marking specific messages read without listing/marking
    everything else. In JSON mode, returns the list of ids that were marked; plain text
    prints a line per id.
- **`ask`/`answer`** are thin clients of `TicketManager::ask_question`/`answer_question`
  (docs/design/coordination.md, "Questions do not stop work"): `ask` appends a `question`
  thread entry and blocks the task's readiness until answered (`Conflict` if one is
  already open); `answer` appends an `answer` entry and clears the block. `ask --to WHO`
  (an agent, `role:NAME`, `external:NAME` or `human`; default the caller's spawner, else the
  human) also sends WHO a pointer message of kind `question`; `answer` sends the asker one of
  kind `answer`.
- **`claim`/`release`** are thin clients of `TicketManager::claim_task`/`release_task`
  (docs/design/storage.md, "claims and leases"): `claim` moves a `planned`, unblocked
  task to `claimed` for the calling principal (`Conflict` if it isn't ready to claim —
  not planned, blocked, or already claimed); `release` moves it back to `planned`
  (`Conflict` if the caller isn't the current claimant, including if it isn't claimed at
  all). Neither takes a body: the claimant is always the caller's own token. A claimed
  task drops out of `ready` immediately, since `is_ready` requires `planned`; releasing
  it (explicitly, or via the lease-expiry tick) puts it back.
- **`ready [--all] [--role]`** lists the ready tasks of the highest queue tier that has a
  startable one: `planned`, unclaimed, no open question, no open `blocks` edge naming an
  unresolved blocker (roles-and-lifecycle.md, "ready is computed" and "the queue"; see
  coordination.md for exactly what "unresolved" means in this build). A task in no tier
  is backlog and never shown, even if it is ready. `--all` fans out
  across every daemon in the registry (`bridle daemon list`), each with its own
  discovery-resolved token, instead of just the one daemon `--url`/`--project`/cwd
  discovery would pick. `--role` is accepted but a no-op: tasks don't carry a role field
  yet (a gap, not a design decision).
- **`queue`** without a subcommand is the read-only view; `set` and `add-tier` are PM, orchestrator or human
  only and stored in the state branch's `queue.toml` (roles-and-lifecycle.md, "the queue").
  `queue set` takes one `--tier a,b` per tier, in rank order, and replaces the whole queue.
- **`budget`'s** subcommands (`hold`, `release`, `override`, `override-clear`, `max-workers`)
  are described in [[docs/design/usage-and-budget|usage and budget]]. `max-workers` sets a live
  cap that never stops running workers, only blocks new spawns and resumes.
- **`orchestrator note-session`** is the SessionStart hook that `bridle session orchestrator` registers for
  its own session ([[orchestrator-supervision]]). It reads the hook JSON on stdin and writes
  `$BRIDLE_HOME/orchestrator.session` as `<session id> <transcript path>` (`/clear` gives the same
  process a new id). Local, silent, never fails.
- **Wakes carry the gate** (br-9s8u): background turns never run `UserPromptSubmit`, so `agent wake`
  and `orchestrator wait-for-wake` print the text `focus gate` would add (`focus::wake_text`, over
  `focus::gate`, sharing its per-session nudge throttle) before the wake reasons, for a message, a
  task change or a timeout. Nothing extra outside quiet hours; with `--json` the text goes to stderr.
- **`focus gate`** is the `UserPromptSubmit` hook `bridle session` passes for the advisor and
  orchestrator. It does nothing on a `<task-notification>` prompt (not the human), and its quiet-hours text
  says restarting watchers is always allowed. Inside a `quiet` `[[focus]]` period ([[roles-and-config]], Focus hours) it prints
  hook JSON whose `additionalContext` is "Quiet hours (work) until 6:00 PM ET" plus the nudge
  instruction, on the first prompt of a period and again once 5 minutes have passed, per session
  (last nudge in `$BRIDLE_HOME/focus-nudge.d/<session_id>`, files idle a day are pruned; with no
  session id, the machine-wide `$BRIDLE_HOME/focus-nudge`; an old-format file there is overwritten). With no `[[focus]]`, outside a period, or in a
  project with `focus_hours = false`, it prints nothing. In a `locked` period it blocks every prompt
  (`{"decision":"block"}`, reason "Locked until 6:00 PM. Email bridle@dev.branam.us if it
  matters."). `bridle session advisor`, `bridle session aide` and `bridle advisor start` refuse while locked. Local, never fails. An active override file (roles-and-config, Focus hours) silences it, and
  `bridle status` prints a `focus` line while one is pending or active.
- **`handover`** keeps every agent's note (orchestrator, aide, advisor/<name>, workers) as a record keyed by the writer's identity ([[orchestrator-supervision]] section 7):
  `write` reads a file or stdin (`-`), `list` shows id, time, author and first line, `show` the
  whole note. Latest wins; `bridle orchestrator prime orchestrator` prints the newest under a heading with
  its age, and falls back to `docs/context/orchestrator-state.md` when there is no note (or no
  daemon to ask). **`write` is the one handover command for every agent**: after recording the
  note it signals "state written, restart me" for the caller's own session, chosen from the
  environment the launcher set. `BRIDLE_AS=orchestrator`: `POST /v1/orchestrator/handover`
  ([[orchestrator-supervision]] section 6), and the daemon stops the session (SIGTERM, SIGKILL
  after 15 s) and relaunches it at once. `BRIDLE_AS=aide` or `advisor`: the same self-restart as
  `session restart --fresh` (detached, below), since the note is already the handover.
  A worker (`BRIDLE_AGENT_ID`): records only; the daemon resumes workers. No identity (the
  human at a terminal): records only. `--no-restart` records only, for a note written
  mid-session. Nobody can restart another's session this way. `handover done` (and
  `orchestrator handover done`) is a hidden, deprecated alias for the marker alone: it prints a
  note on stderr and goes away in a later release.
- **`wait-for-wake`** is `GET /v1/orchestrator/wake` ([[orchestrator-supervision]] section 5),
  replacing `scripts/orchestrator-watch.sh`. It prints each wake as `<reason>: <text>` and its
  detail as JSON (`--json`: the list of wakes), exits 0, and prints `nothing` when the wait
  ends quietly: the CLI asks for 6900 s (115 min, the cap) unless `--timeout` is lower; the daemon's own
  default of 25 minutes applies only to a caller that sends none. The orchestrator runs it in the background and starts it again on
  every exit. Any other principal gets a 403.
- **`bridle session advisor`** registers the session with the daemon and ends it at exit
  (best effort; see orchestrator-supervision.md, section 6). `bridle status` shows a
  `session    <identity> <project>@<machine> <tokens> up <n>m active <n>m ago` line per running
  advisor; `--json` has `sessions`. `bridle session restart <identifier> [--handover [--reason TEXT]|--fresh]`
  restarts one: it SIGTERMs, then SIGKILLs, the launcher's children (by pid, never by name;
  `BRIDLE_STOP_WAIT_SECS`, default 20, each), fails without typing anything if the launcher is
  still alive, prints "restarted" only once a session with a new pid has registered, and runs
  detached (started by `tmux run-shell -b`, so it is not claude's descendant; own process group
  when there is no tmux; log `~/.bridle/restart-<identity>.log`) when started from inside
  the session it stops, so a session can restart itself (br-4s3z, br-5j35; a handover note
  written in the 2 minutes before the request counts, and if typing into the pane fails the
  launcher goes in a new tmux window; the handover note is a
  record, so a restart never removes it); `bridle session stop <role>[/<name>]` (`advisor/<name>`,
  `advisor`, `aide`, `orchestrator`; human, refused under an agent) asks the session for a handover
  note (told to record it with `--no-restart`; the request is marked read once the note is in, and the daemon marks it read at once when it is queued within 2 minutes after the identity recorded a note, so a replacement session never receives it), waits as `restart --handover` does (its timeout error does not mention `--fresh`, which only `restart` has). No request is sent when the note is already there: one under 2 minutes old, or (stop only, br-ksgq) any note written since the session started with no activity (context update) later than 2 minutes after it; a session that has reported no context gets only the 2-minute rule. With no note and no waiter open (`GET /v1/wake/status`), and no activity in the last 2 minutes (a busy session has no waiter until its turn ends), stop fails at once instead of waiting. It then ends the
  session the same way and leaves it stopped: its waiter is ended through the daemon
  (`POST /v1/wake/stop`, no signal), the tmux shell window stays, and messages wait in the inbox.
  For the orchestrator it also holds the supervisor (`bridle orchestrator hold`). It prints how to
  start again: `bridle session advisor <name>` / `session aide` (each reads the note), or
  `bridle orchestrator release` (br-fpqy); `bridle session keep <identifier>` carries on past a context warning
  or declines a waiting scheduled restart
  (orchestrator-supervision.md, section 6). The hidden
  `bridle session note` is the advisor's SessionStart hook. `events --kind session.context`
  has the threshold crossings.
- **`events --kind orchestrator.context`** queries the orchestrator's context tracking (ct8m
  step 6, br-1fdb): emitted on the first reading of a session's tokens, on a lower reading
  (when compacted), and at most once per 10 minutes when the tokens change. Each event carries
  the session id, token count, context window size and uptime in seconds; use the query to
  answer "how long can the orchestrator run" with data points across sessions.
- **`statusline`** is Claude Code's `statusLine` command, configured in `settings.json`. It
  reads Claude Code's JSON on stdin and prints a short line back: model, context %
  (`context_window.used_percentage`) and token count (e.g., `40.0k`, `1.2M`) when available,
  the `5h`/`7d` rate-limit windows, the current folder and git branch, and the estimated
  session cost last, parenthesized. It runs on every render of the prompt, so its
  daemon calls (the counts, and `POST /v1/statusline` with the session's running cost, tokens and
  identity, hd28) are best effort with a 2 s timeout and never fail the line. `bridle usage` lists
  those sessions as "external sessions", apart from the hosted totals, "not measured" where nothing
  was reported ([[docs/design/usage-and-budget#Where bridle can see usage|usage and budget]]).
  Outside any bridle project the post goes to the machine's fallback daemon (the first live
  project by name) as `external:unbridled/outside any project`; the counts are skipped there.
  The token is a principal only on the daemon that minted it, so a project daemon may refuse
  it (401/403, br-43ka): the post then goes to the other live daemons in turn (by name) until one
  accepts, with ` @<project>` appended to the identity (the session's real project), and if none
  does the line ends with ` | usage not counted` and a warning goes to stderr.

  If `~/.bridle/statusline.token` holds a token, it also appends a short "N working · M for
  you" from `GET /v1/status` (agents in `working`/`starting`, and `unread_human_messages`) —
  a 2s-timeout, best-effort call: no token file, no daemon found, a timeout or an HTTP error
  all just skip the counts silently (logged at `tracing::debug`), never delaying or blanking
  the rest of the line. This is the one case where `statusline` does call the daemon, but
  never with `$BRIDLE_TOKEN` or the workspace's human token file — only this dedicated,
  per-user file (see [[statusline-bridle-counts-with-a-read-only-token-r7cs|r7cs]]).
  Deliberately not `$BRIDLE_TOKEN`: `resolve_token` checks it first, unconditionally, for
  every command, so exporting it in the shell profile would make every human-run bridle
  command (`stop-daemon`, `budget hold`/`override`, `token create`, ...) act as this token's
  principal instead of the human's. The token is **not** scoped read-only or to this route —
  bridle has no per-route/per-token scoping yet, so it can do whatever an `external:*`
  principal can do (send messages, spawn agents, ...); that gap is real, just not solved
  here. One-time setup: if you know the project name and it is registered on this machine,
  run `bridle --project <name> token create statusline --print > ~/.bridle/statusline.token && chmod 600 ~/.bridle/statusline.token`
  to mint an `external:statusline` token and store it where `statusline` reads it (a fixed path under
  `$BRIDLE_HOME`/`~/.bridle`, not the workspace's own `.bridle/`, since this needs to work
  regardless of which project workspace Claude Code happens to be in). If you must use `--url`
  (for a daemon found by bare URL, not in the registry), pass `--url <daemon url> --token "$(cat <workspace>/.bridle/tokens/human)" token create statusline --print > ~/.bridle/statusline.token && chmod 600 ~/.bridle/statusline.token`
  instead — the `--token` is required because `--url` drops the workspace context that the human token is normally read from.
  `--print` is needed because the token is otherwise saved in `credentials.toml` and not printed; the file may hold a `principal ...` line before the token, and `statusline` uses the last non-empty line.
- **`arch-guard`** is Claude Code's `PreToolUse` hook (`workflow/base/hooks/PreToolUse.json`,
  matcher `Edit|Write|MultiEdit`, rendered by `bridle workflow sync`). It reads the hook JSON on stdin
  and, for an edit whose path (resolved lexically against `cwd`) is under `design/architecture/`,
  prints a `hookSpecificOutput` `permissionDecision: "deny"` unless the caller is not a worker
  agent or has claimed an `arch-revision` task; the reason tells it to run `bridle workflow arch propose`
  ([[docs/design/architecture-tier|architecture tier]]). Any error of bridle's own allows.
  Built, not wired in: it runs only where `sync` was run and the resulting `.claude/settings.json`
  committed; bridle's own repo hasn't (no `hooks` in its settings).
- **`kill-guard`** is Claude Code's `PreToolUse` hook for `Bash` (same `PreToolUse.json`, rendered
  by `sync`). It reads the hook JSON on stdin and denies a command that kills by name:
  `pkill`/`killall` as any command in a compound line, or `pgrep` together with `kill`. Plain
  `pkill *`/`killall *` are also in every role's `disallowed_tools` and the session settings' deny list; the
  hook covers what those prefix rules miss. `kill <pid>`, `kill $!` and `kill %1` are allowed.
  Rule `no-kill-by-name`; ticket 75h2.
- **`search-guard`** is Claude Code's `PreToolUse` hook for `Bash` (same `PreToolUse.json`). It
  denies, in any command of a compound line, `find`/`fd`/`du`/`rg` (and `ls -R`, `grep -r`) whose
  path is `/`, `~`, `$HOME`, `/Users` or `/Users/<name>`, and `locate` and `mdfind` (unless
  `-onlyin` a narrower path). Narrower paths (workspace, /tmp, /Volumes/Data, worktrees,
  `~/Library/Caches/ms-playwright`) pass. The reason says where to look. Rule
  `no-whole-disk-search`; ticket rk4b. Existing projects get it on the next spawn (layer hooks).
- **`case-guard`** is Claude Code's `PreToolUse` hook for `Write|Edit|MultiEdit|NotebookEdit` (same
  `PreToolUse.json`, rendered by `sync`). It denies a write whose target, in the same directory as
  an existing entry, has an equal lowercased name (`Foo.md` vs `foo.md`) or a stem that differs
  only by case with another extension (`TimeLog.tsx` vs `timelog.ts`); the reason names both paths.
  Rewriting the exact existing file, and same-case stems (`Cargo.toml`, `Cargo.lock`), are allowed.
  It checks the disk only; files written other ways are caught by `bridle case-check` (same
  collision logic over `git ls-files`, directories included), which the typescript pack's
  `typescript.file-naming` rule has projects add to `commands.check`. Rule `no-case-colliding-paths`.
- **`link-check`** is Claude Code's `Stop` hook, installed with `bridle focus reply` in the
  orchestrator, advisor and aide session settings (`REPLY_HOOK` in `session.rs`, `timeout` 5 s;
  ticket 9dcz, rule `link-ids-for-the-human`). It reads `last_assistant_message` and blocks once
  with the IDs and their `bridle link` URLs when the reply names IDs outside any Markdown link,
  `[[wiki]]` link or URL. Counted: the project's task IDs (`br-xxxx`) always, and a bare 4-character
  ID only when it is in the ID alphabet and a file in `docs/tickets/open` or `resolved` ends in it.
  Skipped: code, paths, longer words, capitals. Allows (prints nothing) on `stop_hook_active`, with
  no `[gateway] public_url`, with nothing to flag, and on any error or timeout. It does not see
  `bridle send` or comment text.
- **`waiter-check`** is a `Stop` hook installed beside `link-check` (same `REPLY_HOOK`, `timeout`
  5 s; br-sz22), so every project gets it at its next `bridle session` start on a new binary. It
  asks `GET /v1/wake/status` and blocks once when the turn ends with no `bridle agent wake` open
  for this session (`BRIDLE_SESSION_PID`; the orchestrator's launcher sets none, so any
  orchestrator wait counts). Silent after `bridle agent wake --stop` until the next wait, on
  `stop_hook_active`, outside an aide, advisor or orchestrator session, and on any error or
  timeout (an older daemon included).
- **`stop-check`** is Claude Code's `Stop` hook, registered only for the worker role
  ([[docs/design/coordination#How agents actually hear things (Claude Code integration)|coordination.md]],
  [[docs/spikes/05-stop-hook-findings|spike 05]]). It reads the hook's JSON on stdin; if
  `stop_hook_active` is set it allows immediately (Claude Code silently overrides a hook
  after 9 consecutive blocks in one turn, so a well-behaved hook blocks at most once per
  turn). Otherwise it lists the calling principal's own claimed tasks
  (`?claimed_by=me`) and blocks — printing the flat `{"decision":"block","reason":"..."}`
  spike 05 confirmed, not the `hookSpecificOutput` wrapper — on the first one with no
  thread entry (note, question or answer) from itself at or after `claimed_at`; naming
  the task and telling the agent to `bridle ticket release` it or leave a `bridle ticket comment`
  first. It also blocks when the tree looks finished (clean, commits ahead of local `main`/`master`)
  and a claimed task has no summary or no thread entry from itself starting `done:`, telling
  the agent to *run* `bridle ticket summary` and `bridle send ... done:` (workers were printing
  them). Before that report check, a finished-looking tree also has to have passed the
  project's `commands.check_worker` (falling back to `check`) on the tree at the current HEAD: the hook
  runs it itself when `<git-dir>/bridle-check-passed` doesn't name HEAD's tree, records the tree there on
  success (never committed), and otherwise blocks
  with the tail of the output. bridle's own `just check` ends with `record-pass`, which records the working tree's id there, so
  a worker's green run counts for the commit of that tree and the hook skips the rerun; a tree changed after the run
  reruns. While the hook runs the check it keeps `<git-dir>/bridle-stop-check-running`, and the daemon's stall detector
  skips an agent whose marker is under 30 minutes old. The hook is registered with a 30-minute timeout for this. Any error of bridle's own (unparseable stdin, no daemon reachable, an API
  error) allows rather than blocks: a bug in bridle's own tooling must never trap an
  agent from stopping.
- **`prime orchestrator`** prints a fresh orchestrator session's opening context in one
  go (docs/tickets/open/one-command-orchestrator-handover-d4mz.md, step 2): the role
  prompt (`workflow/base/roles/orchestrator.md`, generic: `{project}` becomes the current
  project's name, the `--project` value or the directory name, e.g. in the credentials-entry
  snippet), followed by the project's own `.bridle/roles/orchestrator.md` when present, the
  newest handover note with its age (or, with none, `docs/context/orchestrator-state.md` when
  the project has one), then the startup steps (check in with
  `status`/`agents`/messages, start the watcher, keep the workforce's
  work moving, verify merges, watch context). The advisor role
  (`workflow/base/roles/advisor.md`) is generic the same way and points at an optional
  `.bridle/roles/advisor.md`. The note is fetched from the daemon
  best-effort (no daemon or no note: the state file); the files are read from the current directory, so run it from the repo root, as
  `bridle session orchestrator` does when it uses this as `claude`'s opening prompt.
  It carries no resolved workflow rules (neither does `prime advisor`): the orchestrator and
  advisor sessions see rules only where their role file names them. Roles other than
  orchestrator, advisor, prototyper, designer, document-reviewer, worker and planner are a clap `InvalidValue` error.
- **`prime worker|planner`** (planner = the `project-manager` rule tag) opens prime to
  those two roles, each for its own role only, to deliver component scope
  ([[docs/design/components|components]]). It prints the rules tagged for the role (or
  untagged), the facts and guide paths from L1–L3; then, for each component named by
  `--component` (repeatable) or else `$BRIDLE_COMPONENTS`, a section of its own: the
  chain's rules (only those a component layer defines, overrides or disables; the L1–L3
  ones are above), facts and guide paths, resolved separately per named component so two
  chains never merge, and docs pointers (the component's `docs` folder, which of
  README.md and roadmap.md exist, README.md inline when ≤40 lines; ancestors get none).
  A last line lists the components not named with their docs folders, which is what
  makes the scoping soft. Local, reads the current directory, renders nothing to files;
  an unknown component id is an error. `--task ID` (worker) fetches the task, and an `explore` one
  gets the exploring agent's paragraph first ([[docs/design/explorations|explorations]]).
  Built, not wired in: no role prompt, hook or skill tells a worker or project manager to run it.
  Their resolved rules reach them anyway, in the system prompt; the facts, guides, component
  sections and the explore paragraph reach no agent.

## Planned

Commands for the phases after v1 ([[docs/proposal/build-order|build order]]),
as a first cut:

```
bridle task <cmd> at in_review|accepted          states not built yet
bridle handoff                                   bridle accept <id> (human only)
bridle inbox --inject
bridle agent spawn <role> <task>   bridle review
bridle take|give <agent>                         human takeover of a headless agent
bridle workflow rules show|propose                        `explain`/`diff --project-layer` are built (see Built)
bridle workflow trace coverage                            the other `trace` commands are built
bridle workflow explore adopt                             `new`/`conclude`/`abandon` are built
bridle usage --by project|kind|task|trend|compare   `role|model|agent` are built
```

The command name and a short alias are open:
[[command-name-and-short-alias-sqt6|command name]].
