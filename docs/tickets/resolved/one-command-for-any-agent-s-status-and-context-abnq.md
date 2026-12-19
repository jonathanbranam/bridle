---
id: br-abnq
title: One command for any agent's status and context
kind: feature
created: 2026-10-05
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-19T15:42:31Z
---

## The ask

## The ask

The human, 2026-10-05 (NUC): "this should be an easy and direct command to find the context of any agent that we can run. It should just return status and context information about that agent, so we're tracking the context."

Today workers and managers show CONTEXT in `bridle agents`, but interactive sessions (advisor, aide, orchestrator) appear only in `bridle status --json` under .sessions (identity, pid, pane, tokens, started_at, last_activity). Finding the notes advisor at 227K took --help reading, jq and tmux capture-pane.

## What's wanted

- One command, e.g. `bridle context [<agent|session>]` (or `bridle agent status <name>` covering sessions): state, pid, uptime, last activity, context tokens and where they sit against the 150k/200k/250k/300k steps (see gq9r), and whether a handover is planned.
- With no argument: one line per agent and session in the project.
- Sessions also listed in the plain `bridle status` and `bridle agents` tables.

Pick one command name, keep it a read of what the daemon already records. Update docs/design/cli.md. Verify: just check, plus a CLI test with a fake session record. No migration (read-only).

Source: orchestrator@nuc, 2026-10-05.

## Widened, 2026-12-19: say what state the agent is in, and why

The human, 2026-12-19 ~9:40 AM ET (to aide), verbatim:

> 4. improve the "i looked for a waiter" solution that agents use. Lots of agents tell me this "other agent xyz has a waiter running". I'd like a more robust and direct command from bridle that other agents and I can call. some kind of agent status check that investigates an agent and responds with a better answer, from whatever we can glean through cc or any mechanism. I think multiple things should be returned for agent status:
>
> - do they have a proper listener running
> - are they actively in a turn working
> - are they stuck at a permission prompt
> - are they waiting for UserPrompt (no agent should ever use this, but it also stalls a session)
> - any other agent state we can detect

Proposed command: `bridle agent status <name>`, for sessions and spawned agents. First line is a verdict (working / listening / stuck: why / not running / unknown), then the evidence:

- process alive; pid and tmux pane; uptime; context
- listener: a waiter open on the daemon, for this identity and from this session (identities are shared), and its process alive
- turn: working, or finished, and since when
- blocked: permission prompt (and the command, if known) or question dialog, and since when
- unread messages: how many, the oldest's age
- last activity; last turn ended in an API error; usage limit reached; held or draining; daemon unreachable

When sources disagree or one is missing it says `unknown` and shows them; it never guesses "fine". The diagnosis lives in the daemon so the stall detector uses the same code. Any agent may call it, `--project` included. Role text that says to check `waiter_open` (aide.md, orchestrator.md) points at this command instead.

Sources, as found on dalek with Claude Code 2.1.353:

- `~/.claude/sessions/<pid>.json` has `status` and `statusUpdatedAt`. Seen live: `busy`, `idle`, and `shell` on sessions whose daemon had a waiter open. `claude agents --json` showed those same `shell` sessions as `busy`, so it can't separate listening from working.
- NOT verified: how that file looks at a permission prompt or a question dialog. Check this first with a throwaway session. The file is undocumented, so treat it as one source and add it to the contract suite.
- Hooks: `Notification` with `notification_type: permission_prompt` (docs/research/01-agent-runtime.md 4.3), a second source for prompts.
- The daemon: waiters, messages, the session registry, the orchestrator pid file (on dalek-home, `.sessions` was empty while the orchestrator ran, so it must be covered separately), spawned agents' state.
