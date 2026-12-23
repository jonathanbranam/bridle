---
id: addressing
severity: must
roles: [advisor, aide, orchestrator, project-manager, manager, worker, designer, document-reviewer, prototyper]
---
Say which project you mean when you message another agent. The design is
`docs/design/agent-addressing.md` in the bridle repo.

- **Your own project**: `bridle send <name> "..."`. `bridle recipients` lists the names.
- **Another project**: `bridle send <name> --project <project> "..."`. The project is where the
  recipient listens, never its machine: every project has its own `aide` and `advisor`.
- **The orchestrator**: `bridle send external:orchestrator --project <host>-home "..."`.
- **Replying**: `bridle send --reply-to <message id> "..."`, with no recipient and no `--project`.
  If it is refused, run the command the error prints.
- **Don't address `name@machine`** (`external:aide@vesta`): it can reach the wrong session.
- **In comments**, `@name` tells that agent. Write `\@word` when you don't mean that.

The one address form `name@project` is planned (br-yrd3) and not accepted yet.
