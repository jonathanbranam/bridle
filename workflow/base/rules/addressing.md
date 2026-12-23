---
id: addressing
severity: must
roles: [advisor, aide, orchestrator, project-manager, manager, worker, designer, document-reviewer, prototyper]
---
An agent's address is `<name>@<project>`: `aide@bridle`, `advisor/finale@notes`. The design is
`docs/design/agent-addressing.md` in the bridle repo.

- **`<project>`** is where the recipient listens, never its machine: every project has its own
  `aide` and `advisor`. `--project <project>` means the same.
- **Your own project**: a bare name, `bridle send <name> "..."`. `bridle recipients` lists the
  names and projects.
- **The orchestrator**: `bridle send orchestrator@<host>-home "..."`.
- **Elsewhere an agent is named** (`agent status`, `message list --for`, `ticket ask --to`,
  `--watcher`), the same form works.
- **Replying**: `bridle send --reply-to <message id> "..."`, with no recipient and no `--project`.
  If it is refused, run the command the error prints.
- **Don't address `name@machine`** (`external:aide@vesta`): it is refused unless it means exactly
  one session.
- **In comments**, `@name` tells that agent. Write `\@word` when you don't mean that.
