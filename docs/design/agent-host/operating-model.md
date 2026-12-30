# The agent host: operating model

The agent host is the part of bridle that runs agents: a long-running daemon,
the API every client uses, and the supervisor that hosts headless Claude Code.
It is **built** (v1), and everything later (tasks, layers, specs, the
integrator) sits on the same daemon and API.

## What it does

Start bridle against a clone, in the foreground or as a background daemon.
Then drive it from a CLI that the human, the human's own orchestrator agent,
the agents bridle hosts, and later a TUI, GUI or MCP server all share:

- **spawn** headless Claude Code agents, each in its own git worktree (or the
  clone, or a given directory), with a role that sets model, prompt, tools and
  permissions;
- **message** them. Messages go to an agent, to the human's inbox, or from one
  agent to another, with delivery tracked;
- **observe** them: status, the live event stream, transcripts and usage;
- **control** them: interrupt, stop, resume after a crash or daemon restart,
  and remove them with their worktree;
- **record who did what.** Every action carries the principal that caused it:
  the human, a bridle-hosted agent, an external agent (the orchestrator) or
  bridle itself ([[docs/design/agent-host/principals|principals]]).

## The flow

1. **Create a workspace folder.** It's the daemon's home: it holds the clone,
   the worktrees and bridle's state ([[docs/design/agent-host/daemon|daemon]]).
2. **Clone the project's integration branch** into it (`main` by default —
   see "Branch pattern", below).
3. **Run `bridle serve` in the clone.** Bridle reads `<repo>/.bridle/config.toml`
   if present (roles, defaults); the file is optional. Bridle needs no worktree
   for itself: it never edits code, and its state is a SQLite file under
   `<workspace>/.bridle/`. Agents get worktrees under `<workspace>/wt/<agent>` (the default `[worktrees] layout`),
   on branches `bridle/<agent>`. The clone's own checkout is left to the human
   and the manager.
4. **"Start working" means starting the manager**: `bridle agent spawn manager`, or
   it autostarts with the daemon by default. Bridle is
   mechanism: it spawns, delivers, supervises, records and (later) integrates.
   Deciding what to work on is judgement, so it's the manager's job
   ([[docs/design/roles-and-lifecycle|roles]]). The work comes from the task queue
   (`bridle queue`, `bridle task ready`), which the project manager (or the orchestrator) fills.
5. **The orchestrator talks to bridle through the CLI**, with a token that
   identifies it as `external:orchestrator`. It never needs the repo: when
   bridle is remote, its only view of the code is through bridle and the
   agents it hosts. It is optional; bridle runs without it.
6. **The CLI works at any time, from a terminal, TUI, GUI or agent.** The CLI
   is an API client, so a TUI or GUI uses the API directly and gets the live
   event stream ([[docs/design/agent-host/api|API]]).
7. **Human actions are distinguished from agent actions.** Every API call is
   authenticated by a token that names a principal, and every event records it.
   On one machine, as one Unix user, this is *attribution, not security*
   ([[docs/design/agent-host/principals|principals]]).

**The channel is HTTP from day one**: JSON over HTTP for commands, Server-Sent
Events for the live stream. It listens on `127.0.0.1` by default. Listening on
another interface is one flag, which lets the workforce run remotely while the
orchestrator and TUI stay on the laptop.

## No-manager mode

A project can run without a standing manager: `[roles.manager]` with `autostart = false` and
`resume_on_restart = false`. The orchestrator starts one (`bridle agent spawn manager`) when the
human asks or there is work, and stops it when nothing is ready or running. Manager-bound notices
meanwhile: "task filed" goes to the orchestrator; CI failures on `main` go to the human and wake the
orchestrator; main-moved notes go to workers, not the manager; `main` moving doesn't wake the orchestrator
(pdmd: it needs no decision).

## Disk monitor

Decision (ticket m3wq): the daemon runs the check, on a timer, not a role polling, because it
must keep working when no manager or orchestrator is up and costs no tokens. Every
`[disk] check_interval` (default `1h`; `0s` turns it off) it reads free space on the workspace
volume and the allocated size of the clone's `target/`, `wt/` and `.bridle/`
(`bridle-daemon/src/disk.rs`; the walk runs in `spawn_blocking`). Each reading is logged at
`info` and recorded as a `disk.checked` event (`{free_bytes, total_bytes, target_bytes,
worktrees_bytes, data_bytes}`), so growth over time is queryable from the event log. Only a real
problem reaches the human's inbox ([[stop-status-notes-to-the-human-inbox-kp3f|kp3f]]): free
space under `[disk] min_free_gb` (default 20) sends one note with the sizes and a remediation
(`cargo clean`, remove finished worktrees), and not again until free space has recovered and
dipped again. Each tick also removes landed worktrees nobody uses (ticket mhfx): a `wt/<name>`
checkout with no agent record, whose branch is merged into the clone's `HEAD`, with a clean
`git status` and no open files, goes through `git worktree remove` (the branch stays), logged and
recorded as a `worktree.removed` event `{path, branch}`. Separately, after every land (under the
landing lock, so no check is building) the integration worktree's `target/debug/{deps,build,
incremental}` is pruned of everything older than now once `deps` holds over 30K entries
(`warm_build::prune_after_land`); it does not depend on `[integration] warm_build`. Investigating growth is left to whoever reads the events.

## Load watch

Decision (ticket 58c9, first slice): the daemon samples the machine's 1-minute load average
every `[machine] check_interval` (default `30s`; `0s` turns the watch off) and divides it by the
core count (`bridle-daemon/src/load.rs`). It reads `/proc/loadavg`, else `sysctl -n vm.loadavg`:
`unsafe` is forbidden here, so no `getloadavg` call. The last reading is in `bridle status`
(`load`). The keys are read from the project's `.bridle/config.toml` (the machine file's `[machine]`
section holds other keys that the daemon doesn't read; moving these there is not yet done). While load per core is above `[machine] load_per_core` (default 2.5; zero or less never
holds) new spawns are refused with a conflict, like a budget hold (`--ignore-budget` skips it);
a held spawn is refused, not queued: retry once the load falls. The orchestrator gets one note per crossing (not
per tick) with the load and the top three CPU consumers by command name (`ps`); its role says to
add no work and wait. If a bridle-owned process (`ps`, `bridle*`, `claude`, `fake-claude`) is among the three, the note says so and to find the cause now. Notes are rate-limited (ticket tnyt): after one, the next waits until the
load has stayed under the threshold for `[machine] load_quiet_below` (default `10m`), and none
is sent within `[machine] load_note_gap` (default `30m`) of the last note sent by any daemon on
the machine, which `~/.bridle/load-note.stamp` (epoch seconds, written atomically) records; a
missing or unreadable stamp means send. The hold itself is not rate-limited. Events: `load.hold.started` (`{load1, cores, per_core, threshold, consumers}`) and `load.hold.ended` (`{held_secs}`, summable). When spawns were held more than 60 of the last 120 minutes, the orchestrator and the human get one note (at most hourly): "Spawns have been held N minutes of the last 120: investigate the cause now". A refused spawn of a critical task is not a trigger yet: spawn requests carry no task. Resumes and renews of existing agents are not held, and running agents are
not wound down (rejected for now: by-priority wind-down and cross-project coordination, design
xypj; killing processes; fixing the cause, a target-dir copy at spawn).

## CI watcher

`[ci] github = true` in `.bridle/config.toml` makes the daemon watch GitHub Actions for the
integration branch (`bridle-daemon/src/ci.rs`, a background loop like the governor's; it
shells out to `gh` from the main clone, so `gh` must be installed and
authenticated). Every minute-long tick it lists the branch's 50 most recent runs
(`gh run list --branch <integration>`) and groups them by commit. Each commit whose runs are
all `completed` and not yet reported is reported, oldest first, so several pushes between two
ticks each get their own result and the first red one wakes the manager at once (ticket ysmu:
the old watcher followed only the newest tip, so commits pushed while it polled one were never
reported). A commit with no runs yet is not in the list and appears on a later tick. On its
first look (daemon start) only the newest commit is news; older ones are history, and the first
look's newest push order is a floor: a later unseen commit below it is history too, never news
(br-h2mh: `gh` once returned weeks-old runs, which had been announced as new). For each
reported commit it emits `ci.completed` (`{sha, conclusion,
url, failures}`; `conclusion` is `success`, `failure` or `cancelled`; `failures` is text on a
failure, else null) and remembers the result for
`bridle status`, unless a newer commit's result is already remembered (br-9qkf): an older commit
that finishes, or passes a re-run, later is still reported (event, and wake on failure) but never
replaces the newer status. "Newer" is push order, taken from the id of the commit's first run,
not finish time. A re-run of the remembered commit does update it. On `failure` only, it sends a note to the first running `manager` agent (the
human if none): "CI failed on <sha>: <failures>; <url>. Don't merge until it's green." The
`ci_failed` wake carries the same `failures` text. It names each job that did not succeed
(`cancelled` ones too), its failed step or "no steps run", and its failure annotations, so no
reader needs `gh`; they come from `gh run view <id> --json jobs` and
`gh api repos/{owner}/{repo}/check-runs/<job id>/annotations`. For a `failure` job it also reads
the log of its failed steps (`gh run view --job <id> --log-failed`) and adds the tests nextest
reported as failed (the first 5) and the first `panicked at` line with its message (br-brjp).
`bridle ci` prints the same text under its status line (`CiStatus.failures`; absent for a result
taken as history after a restart).

**No-runner re-run** (br-yuf7). GitHub sometimes cancels a job it never gave a hosted runner
(macOS arm64 capacity), and the run concludes `failure`. If every non-success job of a commit's
failed runs is `cancelled`, ran no steps and has a "was not acquired by Runner" annotation, the
daemon runs `gh run rerun <id> --failed` and reports nothing yet: no event, no wake, and
`bridle ci` keeps its previous result. It does so at most twice per run, counted by GitHub's run
`attempt` (so a restart does not reset it, and a re-run by hand counts too). The finished re-run
is reported as usual; a third no-runner failure is reported, as is any other failure, jobs that
cannot be listed, or a `gh run rerun` that errors. A missing or failing `gh run list` is one
logged warning until the next success, and the next tick retries. The daemon looks once as it
starts, then every minute. The first look after a restart reports the newest commit again, so a
red tip is reported again then. `bridle ci` reads the remembered result (exit 0 only when it is
`success`): the newest finished commit, by push order. It is in memory only, so after a restart
it is filled from GitHub's list, including older commits while the newest is still running;
those are history, never announced (no event, no wake). With no result, `bridle ci` says
whether `[ci] github` is off or no finished run has been seen.

## Branch pattern

A project names its branches with `[branches]` in `.bridle/config.toml`
(`bridle-daemon/src/config.rs`, `BranchesConfig`): one setting doubles as
both "where new work branches from" and "where completed work merges to and
pushes to", so there's a single knob, not two.

```toml
[branches]
integration = "dev"    # work merges here, agent worktrees branch from here (default "main")
release = "main"       # optional; unset means the trunk pattern (below)
```

Exactly two shapes, KISS (the human, 2026-09-28: "some projects work
directly on main, others use a dev branch... don't add complexity for other
approaches"):

- **Trunk** (`release` unset, bridle's own pattern): work merges into
  `integration` (`main` by default); releases are tags on it, cut by the
  orchestrator (below). Bridle's own project sets nothing, since the default
  already matches.
- **Dev + release** (`release` set): work merges into `integration` (e.g.
  `dev`); `release` (e.g. `main`) only moves when `integration` is merged
  into it for a release — done by the orchestrator or the human, not by the
  ordinary worker/manager merge described below.

When `integration` is unset the daemon requires a local `main` branch and refuses to
start without one, naming `branches.integration` (a `master` project sets it explicitly).

Every role's system prompt states the project's actual `integration`/
`release` branches as a plain sentence (`bridle-daemon::config::
stable_system_prompt`), and `workflow/base/skills/worker/SKILL.md` and
the base role prompts (`workflow/base/roles/*.md`) and manager skill reference them as `{{branches.integration}}`
/ `{{branches.release}}`, the same templating `{{commands.check}}` already
uses (docs/design/workflow-layers.md, "Per-project command bindings") — so
no prompt hardcodes a branch name. The role prompts and skills likewise use
`{{commands.check}}` for the definition-of-done command.

**Rules reach daemon-spawned agents in the system prompt.** After the role prompt, every
spawned, resumed or renewed agent's system prompt carries `## Workflow rules`: its role's
resolved rules from the base, pack and project layers (`Config::role_rules_text`, called from
`supervisor.rs` on spawn, resume and renew; [[roles-and-config]]). Role prompts cite rules by
id (`kiss`, `yagni`), not by bridle's own paths. Component (L4) rules, facts and guides are not
included. The orchestrator and advisor sessions are not daemon-spawned: their opening prompt is
`bridle orchestrator prime orchestrator|advisor`, which carries no resolved rules. `bridle workflow sync`'s CLAUDE.md
block, which points at the rule files, only exists where someone ran `sync`; bridle's own
CLAUDE.md has none.

**Enforcement, not just prose.** When `release` is set, every role except
`orchestrator` gets `Bash(git push origin <release>)` added to its
`disallowed_tools` automatically (`config::apply_branches`) — additive and
so, per the override semantics in
[[docs/design/workflow-layers|workflow-layers.md]], **locked**: a project
config can't remove it. The orchestrator is exempt because cutting a release
is its job. Raw `git push` stays denied to workers (`Bash(git push *)` in the
project's worker `disallowed_tools`); this closes the one door a manager would
otherwise have to the release branch.

**Workers push their own branch (br-t7ya).** The one door is `bridle push-branch`
(`push_branch.rs`), run from the worker's worktree. It runs `git push origin
refs/heads/bridle/<name>:refs/heads/bridle/<name>` and nothing else: it refuses any option
(`--force`, `-f`, `--delete`), any refspec (`+x`, `a:b`), more than one name, any branch but
`bridle/$BRIDLE_AGENT_NAME` (the integration branch and other agents' branches included), and a
worktree where that branch is not checked out. The deny rule is unchanged, so a worker cannot push
by any other route; the owner-only pre-push hook still guards the integration branch for every
other pusher. A worker pushes at least when it marks its ticket built (`workflow/base/roles/worker.md`).
At the landing's cleanup step the daemon also runs `git push origin --delete bridle/<name>` in the clone
(br-pm2r): only `bridle/*`, only when the branch is on the integration branch (or already gone
locally) and exists on origin. A failure (no remote, no permission) is logged and never fails the
cleanup; the integration branch and non-`bridle/` branches are never deleted.

*Picking it up in a project with custom tool lists (ticket xebc).* Nothing to change in
`disallowed_tools`. A worker role whose `allowed_tools` is `Bash` or `Bash(bridle *)` already
permits the command; one that lists Bash patterns needs `Bash(bridle push-branch*)` added. The
role text arrives with the next `bridle workflow` vendoring/upgrade of `workflow/base/roles/worker.md`.

### Trial onboarding

Per `workflow/base/rules/existing-projects.md`: the human's real projects are
never touched by an agent without review. An onboarding is a **trial**: the
orchestrator clones the project's real integration branch (`main` or `dev`)
to a fixed branch, `bridle-adopt`, pushes it, and the trial's own
`.bridle/config.toml` sets `[branches] integration = "bridle-adopt"` (with
`release` left unset — a trial never cuts a release). `bridle-adopt` sits
outside the `bridle/<agent>` branch namespace (a `-`, not a `/`, after
`bridle`), so it can't collide with an agent's own branch; `validate_agent_name`
(`worktree.rs`) separately reserves `state`, since `bridle/state` is the
state branch. Nothing about the setting itself is trial-specific: it's the
same `integration` key, pointed at a different value, so `main`/`dev` are
mechanically never a push or merge target for the trial's own agents at all,
not just conventionally avoided.

**Where the manager merges, during a trial.** The manager's `workdir = repo`
role runs in the daemon's one main clone, which the human also uses
day-to-day for the project's real branches. Checking that clone out to
`bridle-adopt` would disturb whatever the human has checked out there. The
simpler alternative — and the one bridle uses — is to leave the main clone
alone and give the trial's manager a `workdir` pointing at a dedicated
worktree checked out on `bridle-adopt` instead (`bridle agent spawn manager
--cwd <trial-worktree>`; `Workdir::Path` already exists for exactly
this, `supervisor.rs`). No new mechanism: the trial just uses the spawn-time
override every role already has, instead of the role's own `workdir =
"repo"` default.

## Merging completed work

**Bridle merges its own completed work into the integration branch**; the
human doesn't have to. Progress would otherwise stop at every finished
branch. The manager does it, or the orchestrator when there's no manager, in
the clone:

1. The worker brings its branch up to date: it merges the **local**
   integration branch (`git merge --no-ff <integration>`, never `origin/*`)
   into `bridle/<agent>`, resolves any conflicts, runs `just check` (or the
   project's equivalent) and commits. A worker never touches the integration
   branch directly and never fetches or merges from a remote.
2. The merger checks that the integration branch is an ancestor of the
   branch (`git merge-base --is-ancestor <integration> bridle/<agent>`),
   that the worker's worktree is clean, and that the diff does what the task
   asked and nothing else. The merger verifies the check before landing, never on the worker's word alone.
   Anything short of that goes back to the worker.
3. `bridle land <task-id>` (the integrator, [[roles-and-config|roles and config]]): under a
   daemon-wide lock, it squash-merges the branch into one commit (subject `<task id>: <title>`, the task summary as
   body, `Task:` and `Branch:` trailers) in `<workspace>/integration`, runs `[integration] check` there (first running `[worktrees] setup`, e.g. `npm ci`, in that worktree so a JS project has its `node_modules`; skipped on a fast-forward of an unchanged base), and only then moves the
   integration branch (if it moved meanwhile only by commits under `[integration] check_skip_paths`, e.g. `docs/**`, the squash is replayed on the new tip without re-checking; any other move fails "moved, retry"), so a red or conflicting merge never lands. The branch is found from the
   task's claimant, or `--branch`. The integration branch reads as one commit per task (sq4m, tr7k); the
   `Branch:` trailer is how the landed branch is recognised as merged, unless the branch has commits
   newer than the landing (a reused branch), which stay unmerged (x3xk).
4. `bridle push` (human, orchestrator and managers; it runs `git push origin <integration>` in the clone), straight after the merge, so the remote
   never lags the clone. A rejected push is a `push.failed` event (project, branch, git's first
   stderr line) and a message to the orchestrator and the human, and the command exits 1, so it never
   depends on the pusher's own report (8umh). Only the owner's clone can push it (8z7j): a `pre-push` hook that
   `serve` and `bridle workflow sync` install in each clone runs `bridle machine push-check`, which compares
   this machine with `owner.toml` on `bridle/state` (a fresh fetch of origin's, else the local
   branch; no readable owner refuses) and refuses with the owner's name and `bridle project
   take-over`. Other branches and tags pass; `--no-verify` and `core.hooksPath` edits are denied
   to agents (locked), not to the human.
   **Direct commits** (8ay6): commits made straight on the integration branch (tickets, notes, by
   the orchestrator, advisors and aides) never pass through `land`, so the owner's daemon pushes
   them: every 30 seconds (`autopush.rs`) it runs a local `rev-list` against `origin/<integration>`
   and, when the branch is strictly ahead, `git push origin <integration>` (no fetch; never a
   force; behind or diverged is left to the origin watch below). A rejection is a `push.failed`
   event and a note to the human and the orchestrator, only when the push fails again on the
   next tick (a one-off race between pushers stays quiet), and never when, after a re-fetch,
   `origin/<integration>` already contains the local branch (the manager pushed it first; `bridle push` treats that as success too, ticket 54sp), then once per distinct error while it
   is retried each tick. The note names git's reason line (`! [rejected] ...`, `error: ...`). Only a daemon that holds the project's ownership runs it, and `[state] push =
   false` turns it off. This is what makes "the remote never lags the clone" true for docs too. Projects with `[state] push = false` have no
   owner file and get no hook. `land` never pushes: only the merger pushes, and only the integration
   branch and (trunk pattern) release tags; workers never push. The release
   branch, when a project has one, is never a target of this step at all
   (mechanically denied — see "Branch pattern", above).
   **Origin watch** (k6jd): the manager (`Bash(git *)`) and the orchestrator
   (`Bash(git fetch origin)`, read-only) may fetch; workers may not. Every 10 minutes the
   daemon runs `git fetch origin` in the owner's clone and compares the integration branch
   with `origin/<integration>` (`git rev-list --left-right --count`). Any difference is a
   `git.diverged` event (`{integration, ahead, behind}`; zeros when back in step) and one
   note to the orchestrator, sent again only when the counts change. Ahead with nothing behind
   is the normal state between a direct commit and the next autopush, so it counts only when it
   persists to the next look; behind > 0 counts at once. `bridle daemon doctor`
   shows the same as "N ahead, M behind", and a failed fetch as a warning. Silent with no
   `origin` or no such branch there.
5. `land` then does what `bridle ticket done <id> --commit <sha> --branch bridle/<agent>` does
   (still available by hand): the daemon
   refuses unless `<sha>` is reachable from the integration branch, marks the task
   `integrated`, resolves the ticket's file (stamps `resolved:`, moves it to
   `docs/tickets/resolved/`, commits that locally as `Ticket <id>: resolved`; nobody
   runs `ticket resolve` after a land; br-ggnp), tells other workers `main moved`, then removes
   every agent on that branch, its worktree and the now-landed branch (`-D`), and notes what it
   removed on the task. Unmerged work can't be lost. `bridle agent rm --delete-branch` still works for
   one agent, and treats a `Branch: bridle/<agent>` trailer on a commit
   reachable from `HEAD` as landed. `bridle status` lists stopped agents whose
   branch has landed (`merged_leftovers`; an empty branch isn't landed, and `daemon_shutdown`
   agents are left out), as a safety net. Landed branches aren't kept; the
   landing commit on the integration branch is the record (the human, 2026-09-28).

The orchestrator verifies the integration branch after each merge (`just
check`, twice, off load). If it's red, nothing else merges until it's green
again; the fix goes forward as a normal task.

### Releases

Bridle is versioned with [SemVer](https://semver.org). The version lives in
`[workspace.package]` in `Cargo.toml`; the tag is `vX.Y.Z`, annotated, on a
`main` commit the orchestrator has verified green. Before 1.0:

- **minor** (`0.x.0`): a build-order phase or agent-host item is complete
  (for example P0);
- **patch** (`0.x.y`): fixes and small improvements since the last tag, when
  they're worth marking;
- docs-only changes don't get a release.

The orchestrator cuts releases: it bumps the version in one commit on `main`,
tags it, and pushes both. A missed or late tag costs nothing, so releases
wait for an orchestrator to be live. For a dev+release project, cutting a
release is also the orchestrator's (or the human's) job: merging
`integration` into `release` and pushing `release` is exactly the one case
"Branch pattern" above carves out of the mechanical deny — building that
release-cut flow itself is future work (out of scope for the branch-pattern
setting described here).

**Escalate to the human instead of merging** when the change is significant:
it rewrites a design decision rather than implementing one, changes what is
human-only or how tokens and containment work, migrates the store in a way
that drops data, deletes work, or the worker or merger flags it for review.
Send `bridle send human --question`, and keep other work moving.

## Several projects at once

Several projects run at the same time on different repos, **entirely
separately**: each has its own workspace, daemon, database and roles, and later
its own tasks, workflow layers and design tree. Nothing is shared between
daemons, so one project's rules can't leak into another's.

To make that workable from one terminal, TUI or orchestrator:

- **Registry.** On start, each daemon writes
  `~/.bridle/daemons/<project>.json` (`{project, workspace, repo, url, pid,
  started_at}`), and removes it on clean shutdown. Stale entries (dead pid) are
  pruned by any reader. `project` defaults to the clone's directory name and is
  set with `--project`. Two daemons can't claim the same name.
- **Selection.** `bridle --project <name> …` (or `$BRIDLE_PROJECT`) targets a
  daemon from the registry. `bridle daemon list` lists them. Inside a workspace,
  the cwd walk picks the right one without flags.
- **Ports.** Each daemon listens on `127.0.0.1:0` by default, so they never
  collide. The actual URL is in `daemon.json` and the registry.
- **Tokens are per daemon.** The human has one token per workspace, and an
  external orchestrator gets one per project it's allowed to drive.
- **A TUI or orchestrator that spans projects** fans out over the registry.
  There's no cross-project daemon.

**The one shared resource is the subscription budget.** All projects draw on
the same account windows ([[docs/design/usage-and-budget|usage and budget]]).
Each daemon records only its own usage:
[[how-project-daemons-share-one-budget-xypj|how project daemons share one budget]].

**Hosting the orchestrator in bridle.** If the human can't run their own agent,
they can host one (`bridle agent spawn orchestrator`, a role like any other) and talk
to it with `bridle send`. Where the one orchestrator should live is open:
[[where-the-single-orchestrator-lives-hj4g|where the orchestrator lives]].
