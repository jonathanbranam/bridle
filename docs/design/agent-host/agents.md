# Agents: spawning, states, stopping, containment

Everything here encodes what [spike 01](docs/spikes/01-stream-json-findings.md)
established; S-numbers are its scenarios. Each agent is one headless
`claude -p` stream-json process, owned by the daemon through its pipes.

## Spawning

`claude` is started with, always:

```
-p --input-format stream-json --output-format stream-json --verbose
--replay-user-messages                       # delivery acks (messages)
--session-id <uuid>        | --resume <uuid> # never both (S7: rejected unless --fork-session)
--model <role.model>  [--effort <role.effort>]
--append-system-prompt-file .bridle/agents/<id>/system-prompt.md
--exclude-dynamic-system-prompt-sections     # S10: shared prompt cache across worktrees
--strict-mcp-config
--permission-mode <role.permission_mode>  --permission-prompts none
--allowedTools <tool>…  [--disallowedTools <tool>…]
[--tools <a,b,c>]                            # role.tools: only these built-ins exist (lean context)
--name <agent name>
--setting-sources project
--settings '{"autoMemoryEnabled":false,"autoDreamEnabled":false[,"hooks":{"Stop":...}]}'
[--max-budget-usd <role.max_budget_usd>]
```

- **`--permission-prompts none`**: anything that would prompt is denied
  automatically, and the denial shows up in `result.permission_denials`, which
  bridle surfaces as an event. Bridle therefore never has to serve an answerer
  for claude's prompts. Routing permission prompts to questions is later work
  ([[docs/proposal/build-order|build order]]); it needs an MCP tool
  (`--permission-prompt-tool`), not a `control_request` bridle answers on this
  same channel — see
  [[docs/design/agent-host/messages#Permission prompts as questions|messages.md]].
- **Environment**: bridle removes every inherited `CLAUDE*` variable and any
  `BRIDLE_TOKEN` (spike surprise 12), then sets `BRIDLE_URL`, `BRIDLE_TOKEN`
  (the agent's own), `BRIDLE_AGENT_ID`, `BRIDLE_AGENT_NAME`,
  `BRIDLE_WORKSPACE` and `BRIDLE_PROJECT`, the git identity `GIT_AUTHOR_NAME`/`GIT_COMMITTER_NAME`
  (`bridle <agent name> (<machine>)`) and `GIT_AUTHOR_EMAIL`/`GIT_COMMITTER_EMAIL`
  (`bridle@branam.us`) so agents never commit as the human (br-4a4v; the daemon's state-branch
  commits use `bridle (<machine>)` and the same email), and `BRIDLE_HOME` set to the agent's own
  `<workspace>/.bridle/agent-home/<agent id>` (not created by bridle), so nothing an agent runs
  can touch the machine's live `~/.bridle` (orchestrator pid/session files, credentials; ticket
  k6b3). Since that home has no `config.toml`, the supervisor also sets `BRIDLE_MACHINE_NAME` and
  `BRIDLE_HOME_PROJECT` (the override, if any) from the real config, and `machine_home` reads them
  when its home has no `[machine]` (br-bfrz). `bridle session orchestrator|advisor` (and the `scripts/claude-*` wrappers) also refuse to start when
  `BRIDLE_AGENT_ID` is set, unless `BRIDLE_LAUNCHER_TEST=1` (tests: stub `claude` on `PATH`,
  temporary `BRIDLE_HOME`). Plus `BRIDLE_COMPONENTS`
  (comma-separated component ids, only when the spawn named any; see
  docs/design/components.md). Other `BRIDLE_*` variables are
  inherited.
- **`PATH` starts with the daemon's own binary directory**, so an agent's
  `bridle` is always the version supervising it, installed or not.
- **No memory**: every agent gets
  `--settings '{"autoMemoryEnabled":false,"autoDreamEnabled":false}'`, so
  Claude Code's auto memory is off whatever the project's or user's settings
  say ([[docs/proposal/decisions|decision 8]]).
- **Hooks**: a role with `stop_check = true` (the worker, by default) gets the `bridle hook
  stop-check` `Stop` hook in the same `--settings` object (30-minute timeout,
  `crates/bridle-claude/src/command.rs`). It is the only hook bridle passes. Workflow layer hooks
  (`workflow/base/hooks/`, e.g. `arch-guard`) are not passed at spawn; they reach an agent only if
  `bridle workflow sync` wrote them into a committed `.claude/settings.json`
  ([[docs/design/cli|cli]], `sync`). Passing them at spawn is planned (34bw step 3).
- **`--setting-sources project`**: every agent loads only the project's
  checked-in `.claude/settings.json`, never the human's own
  `~/.claude/settings.json` or a clone's untracked `.claude/settings.local.json`
  (docs/tickets/open/per-role-claude-settings-for-spawned-agents-4eep.md).
  Per-role scoping beyond that stays `allowed_tools`/`disallowed_tools`
  ([[docs/design/agent-host/roles-and-config|roles and config]]) plus the
  no-memory `--settings` above.
- **`--tools`**: the role's `tools` list, comma-joined. Definitions of unlisted
  built-ins are removed from the agent's context, which is where most of the
  starting-context saving comes from (docs/spikes/08-lean-context-findings.md);
  `--allowedTools`/`--disallowedTools` still gate the calls. If the list holds
  `Skill`, `--settings` also carries `disableBundledSkills: true`.
  `--settings` also carries the workflow layers' `hooks/<event>.json` for every role,
  after bridle's own `Stop` entry (workflow-layers.md, Hooks).
- **Process group**: the agent is the leader of its own process group.
- **cwd**: `wt/<name>` (a new worktree on branch `bridle/<name>` from the
  role's base ref; the path follows `[worktrees] layout`, and a `paired` layout also
  creates the sibling repos' worktrees, [[docs/design/worktrees-and-ports|worktrees and ports]]),
  the clone itself, or an explicit path.
  **One agent per branch**: an explicit path inside another agent's worktree
  (running or stopped) is refused with a 409 naming the fix, `bridle agent renew`
  that agent or `bridle remove` it first. Renew reuses its own branch.
- **Names** are `[a-z0-9][a-z0-9-]{0,39}`, unique (409 on a clash), and
  default to `<role>-<n>`.
- **Identity**: an agent's name, role, cwd and branch are always in its
  system prompt (`render_system_prompt`), as a short sentence after the
  role's shared, cacheable preamble. This holds regardless of whether the
  spawn had a first message.
- **First message**: the spawn request's prompt, or else the role's
  `start_prompt`, is sent as a normal message from the spawner and starts
  the first turn. With neither, the agent starts idle.
- **A failed spawn is rolled back**: worktree, branch, token and agent row, and
  the API returns 500.
- **Spawn waits for readiness, if a first message was sent.** `system/init` is
  a turn-start marker, re-emitted before every turn, not a one-time startup
  handshake (S2), so there's nothing to wait for until a turn actually
  starts. When the spawn had a prompt or `start_prompt`, `spawn` waits up to
  `SPAWN_READY_TIMEOUT` (8s), after sending it, for either that turn's
  `system/init` or the process's exit, whichever comes first, so a bad model
  name or expired auth usually shows up as a `crashed` agent in the spawn
  response itself, not only later via polling. An idle spawn with no first
  message returns as soon as the process is started, since no turn has
  begun to wait on. Either way this is a wait, not a guarantee: a slow init
  that outlasts the timeout is still returned as-is, with no error.
  `POST /v1/agents` always returns 2xx once the process has been started;
  the agent's `state` is the readiness signal, not the status code.
- **Spend cap**: below.

## Spend cap

A role's `max_budget_usd` is passed as `--max-budget-usd`. Claude applies it
per process and checks it after each model call, so a turn can overshoot it
([spike 02](docs/spikes/02-budget-cap-findings.md)). When a turn ends with
`error_max_budget_usd`, bridle emits `agent.budget_exhausted` and stops the
agent (exit reason `budget_exhausted`): every later turn would fail without
calling the model. Its messages wait, pending. `bridle agent resume` starts a new
process, and so grants a fresh allowance. Account-wide limits belong to the
[[docs/design/usage-and-budget#The budget governor|budget governor]].

## Claude Code upgrades

Claude Code updates itself, and bridle relies on behaviour it doesn't
document: mid-turn folding, verbatim replay echoes, the interrupt receipt,
exit codes, cumulative cost, the budget result. Bridle doesn't pin the
version. Instead:

- **The daemon notices a new version.** It records `claude_code_version` from
  each process's first `system/init`, shows it in `bridle status`, and when it
  differs from the last one seen, emits `claude.version`
  (`{version, previous}`) and logs a warning.
- **The contract suite decides.** `just test-contract` runs three live tests
  against real `claude` (Haiku, about $0.10;
  `crates/bridle-claude/tests/contract_test.rs`). If they pass, the version is
  accepted and recorded in `crates/bridle-claude/tests/contract-verified.txt`.
  If not, bridle is fixed forward, not rolled back.

## States

```
 starting ─► idle ◄──────► working ──► (interrupt) ──► idle
     │         │   send/turn end │
     │         └──── stop ───────┴──► stopping ──► stopped      (we closed it)
     └──────────────────────────────────────────► exited(code) (it ended on its own)
                                                   crashed     (EOF with no close from us, or startup error)
                                                   lost        (daemon restarted while it ran)
```

- **starting** lasts only until the process is spawned; the agent is then
  `idle` until its first turn.
- **idle → working** on `system/init`, which is re-emitted before *every* turn
  (S2). **working → idle** on `result`. The result's `subtype`, `is_error` and
  `terminal_reason` are stored on the turn.
- **`stopped`, `exited`, `crashed` and `lost` are resumable.** `bridle agent resume
  <agent>` starts a new process with `--resume <session_id>`. The conversation
  and session id are kept (S7), and so are the cumulative cost counters. The
  model is the one it was spawned with; the role's prompt and flags are re-read
  from the current config. Every `pending` message is then written at once,
  including ones held for `--when idle` when the agent exited, followed by a
  synthetic continuation note (same mechanism as `renew`'s below) so the
  process always has something to start a turn on, even with no pending
  messages. A session only exists for claude once its first turn has started,
  so the store tracks `agents.session_started` (cleared by spawn and renew,
  set on the first `system/init`). If the daemon died before that, `resume`
  can't `--resume` it (claude dies on the first message, p4ks): it starts a
  fresh `--session-id` session instead, stores it, and the continuation note
  points the agent at its handoff. An abnormal claude exit is logged at
  `warn` with its exit code and stderr tail.
  If the resumed process dies before any turn ends without `is_error` (claude
  no longer has the session), the daemon marks the session unstarted and
  resumes once more on a fresh one, as above. `agent.exited` carries the
  claude `stderr_tail`.
- **Stall detection**: an agent that is `working` but has emitted nothing for
  `stall_after` (default 10 min, checked every 30 s) gets an `agent.stalled`
  event, once per silent stretch.
- **Exit codes don't mean crash.** After a stdin close the code is 0 or 1 by
  whether the *last turn* succeeded (S5). So:
  - if bridle asked it to stop, it is `stopped`, with reason `stdin_closed`,
    `sigterm` or `sigkill` by the step that ended it, or `budget_exhausted`,
    `budget_paused` (governor wind-down) or `daemon_shutdown` (clean daemon stop);
  - otherwise exit code 0 or 1, no signal, after some output, is `exited`;
  - a turn whose result is claude's logged-out text (an error result reading "Not logged in ·
    Please run /login") is `crashed` with reason `claude is not logged in in this daemon's
    session` (a crash wake), not an idle: on macOS a daemon started over SSH can't read the
    login keychain, and every turn would answer the same (nrbf);
  - anything else is `crashed`, with the tail of stderr as the reason.

## Diagnosis

`diagnose.rs` (br-abnq) answers "what state is it in, and why" for spawned agents, registered
sessions and the orchestrator (`GET /v1/agent-status`, `bridle agent status`). The stall watch
(br-446k, [[orchestrator-supervision]] section 5) acts on the same reports.

Claude Code's `<config>/sessions/<pid>.json` (`$CLAUDE_CONFIG_DIR`, else `~/.claude`) is
undocumented. Seen on 2.1.353:

| `status` | Meaning |
|---|---|
| `busy` | in a turn |
| `idle` | turn over, nothing in the background |
| `shell` | turn over, a background shell running (a waiter) |
| `waiting`, `waitingFor: "permission prompt"` | at a permission prompt |
| `waiting`, `waitingFor: "input needed"` | at a question dialog |
| no file | at the folder-trust dialog (or no claude) |

The contract suite covers `busy` and `idle`; the `waiting` states need a terminal and were checked
by hand. A session's record is the one for the registered pid or a process below it.

- **Session and orchestrator**: `waiting` is stuck; `busy` working (stuck after 15 minutes with no change to its context file, transcript or status); `shell` with a waiter open from
  this session listening; `idle` or `shell` with no waiter stuck. Unknown: no record, `idle` with a
  waiter open, a waiter that is not this session's, one noted on another project's daemon (the
  orchestrator), or a daemon under a minute old.
- **Spawned agent**: stopped states are not running; `waiting` is stuck; working past
  `stall_after` (and no stop check running) is stuck; idle is listening (the daemon feeds it);
  a disagreement with the record is unknown.

The transcript's tail adds the unanswered tool call (at a prompt) and a last-turn API error.

## Stopping

`bridle agent stop <agent>` snapshots the process tree first, so a child spawned in a
short turn is still seen, then runs the escalation, each step only if the
previous one didn't end the process:

1. **Close stdin.** Claude finishes the current turn and exits in about 0.5 s
   when idle (S5). The wait is bounded by `stop_grace` (default 30 s; `--now`
   skips to step 2).
2. **SIGTERM the process group.** Claude kills its Bash tool trees and exits
   143 (S6).
3. **After 3 s, SIGKILL the process group.**
4. **Sweep** (below). This runs on every exit, stopped or not, because tool
   processes live in *their own* process groups (S4, S6) and SIGKILL orphans
   them.

Stopping an agent that isn't running does nothing and succeeds.

`bridle agent rm <agent>` stops the agent if it's running, then removes its
worktree:

- It first waits for a `resume` or `renew` of the agent that is in flight, then stops the
  replacement (the three take one lock per agent; kenx). Between the old process ending and
  the new one being registered the agent reads as not running, and removing then would delete
  the worktree under a starting `claude`, which exits "Can't access working directory" and is
  recorded as a crash. A `resume` or `renew` that waited for an `rm` gets 404. This covers the
  landed-branch cleanup too. A process that dies unasked is still a crash.
- It refuses if the worktree has uncommitted changes, unless `--force`. It
  checks before stopping a running agent, and again after, since the agent's
  last turn may leave changes.
- It refuses if a process still has a file open under the worktree
  (`lsof +D`), unless `--force`, so removal can't yank the directory out from
  under a straggler the containment sweep missed.
- A directory git no longer lists (record pruned) is deleted directly; without
  `--force` only if nothing but the `.git` pointer is left. A branch that is
  already gone is not an error.
- It keeps the branch unless `--delete-branch`. It refuses an unmerged branch
  (one not an ancestor of the clone's `HEAD`) up front, with 409, before
  stopping or removing anything, unless `--force` too.
- It finishes if the worktree directory is already gone.
- It revokes the agent's token, drops its undelivered messages, deletes the
  agent's row and emits `agent.removed`. Its turns (so its usage), events
  and transcript under `.bridle/agents/<id>/` are kept.

## Renewing

`bridle agent renew <agent>` swaps an agent's process for a fresh one without
losing its in-flight branch work: stop it if it's running (same escalation as
`bridle agent stop`), then start its replacement in the *same* worktree, branch,
role and model. Unlike `resume`, the replacement gets a brand-new session
(`--session-id`, not `--resume`): the point of a renew is a clean context, not
continuity. The agent keeps its id and name, so anything that addresses it
(messages, tasks) doesn't need to know it was renewed. No worktree or branch
is created or removed — `stop` never touches either, so the one from the
agent's original spawn is simply still there to point the new process at.
Every `pending` message is written once the replacement is up, same as
`resume`. Since a renew's whole point is starting fresh, there's usually no
`pending` message to give the new process a turn to start on (unlike `spawn`,
`renew` has no `req.prompt`/`start_prompt` either) — so it also sends a
synthetic continuation note (a `Note` message, same delivery path as `spawn`'s
first message) pointing the agent at its task thread and its own last handoff
note (br-ab66). Emits `agent.renewed`.

`renew` isn't refused by a budget hold (nothing new is spawned; it only swaps a process).

This is also the mechanical primitive under the **context governor**: every 30 s the daemon
compares each running agent's `context_tokens` (its latest `result`'s context size) with its
role's `[context] wind_down_at`. Once past it, the agent gets a `Context handoff:` note
(`when now`; commit WIP, send a handoff note) and is renewed when that turn ends, or after
`[context] wind_down_grace` (default 5 min) regardless. One notice per crossing.

## Containment

The implementation today uses the process table. A `Containment` trait
(research 01 §5.2) is defined for a cgroup implementation on Linux, but isn't
wired in yet.

- **Track**: every 2 s while at least one agent is live (with none, the tick takes no
  snapshot: it forks `ps`, and idle daemons doing it drove machine load up), and just before any stop, snapshot the process table
  once. The read is native, with no fork, and the same on every OS: the `sysinfo` crate (pid, ppid, start time) plus `getpgid(2)` (no `ps` per tick, br-9z2n; one path since br-crht, no `/proc` parser). A native `start` is tagged `s:`; `ps` is the fallback if the native read fails or is empty. A stored start without a tag (an older daemon's) is checked against `ps`; one tagged `n:` (the previous native format, `/proc` ticks on Linux) is never the same process (cannot be compared, so never signalled). Formats are never compared with each other. Prune the agent's *seen* set to what
  that snapshot confirms still exists (a pid that's gone, or reused by a
  different process, is dropped; the check is pid + start time identity only,
  not parentage, so a process re-parented to init is kept as long as its
  pid + start still matches), then add every current descendant of the
  agent's pid. This catches tool process groups before they re-parent, and
  keeps *seen* from growing without bound across a long-lived agent.
- **Sweep**: against that same one snapshot, SIGTERM every seen process
  still alive with a matching start time, wait 2 s, SIGKILL the remainder
  (checked against the same snapshot, not a fresh one -- staleness there
  only risks a redundant signal to an already-dead pid, never a signal to a
  reused one), and emit `agent.orphans_killed` with the count when it killed
  anything. Sweep never takes its own snapshot, so it costs one process-table
  scan no matter how many pids are tracked.
- **Not covered**: double-forked daemons that detach between two scans
  ([[process-containment-on-macos-9trg|spike 9trg]]), and Linux specifics such
  as `lstart` locale and cgroups ([[process-containment-on-linux-2mj9|spike 2mj9]]).

## What bridle records per agent

Every raw line in and out goes to `.bridle/agents/<id>/transcript.jsonl`, in
spike 01's format. From the parsed stream, bridle keeps:

- **agent row**: state, pid and start time, session id, turn count, last event
  time, current turn's start time, cumulative cost, worktree and branch;
- **per turn**: start and end times, result subtype, `is_error`,
  `terminal_reason`, the four token counts and the turn's cost (the difference
  between consecutive cumulative counters);
- **account**: the latest `rate_limit_event` info (it arrives once per process,
  S8);
- **events**: `agent.*`, `turn.*`, `message.*`, `permission.denied`, and
  `tool.use` (name and the command, path or pattern, no output)
  ([[docs/design/agent-host/api#Events|events]]).

Transcript lines are tagged `in`, `out`, `err` or `note` with a millisecond
timestamp. The spawn's argv and pid are recorded as notes, and a resume
appends to the same file.

Assistant content arrives **one content block per event** (surprise 6).
Bridle emits `agent.text` per text block and doesn't try to reassemble
messages.
