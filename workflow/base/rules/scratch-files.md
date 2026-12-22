---
id: scratch-files
severity: must
roles: [orchestrator, project-manager, manager, worker, reviewer, document-reviewer, advisor, aide, prototyper, designer]
---
Drafts and scratch files (handover notes, ticket bodies, check logs, review lists) go in the system
temp folder, never in the clone and never in `.bridle/tmp/`.

- **Where**: `$TMPDIR`, or `/tmp` when it is unset. Leave the files there; the system cleans the
  temp folder up. Don't delete them yourself.
- **Name**: start with who you are: role, project, then agent or session name, then what it is,
  e.g. `advisor-track-web-xmas-handover.md`, not `handover.md`. Every agent on the machine may use
  the same generic name, so a project name alone is not enough.
- **How**: write the draft with the Write tool, change it with Edit, then pass its path to a short
  command of its own (`bridle ticket new ... --body-file <path>`, `bridle ticket summary ... --file
  <path>`). Don't put long text in a shell heredoc, chain the write, the filing and the messages in
  one command, or `rm` a draft. Why: a long heredoc with several bridle commands and an `rm` raised
  a "Dangerous rm operation" prompt that waited for the human and stalled the agent.

Why: the human, 2026-12-22 (ticket br-f7ca): "You should be free to use $TMPDIR or something in the
system instead of cluttering inside of .bridle ... the temp directory should be cleaned up by the
system automatically." And: "don't write a file called /temp/handover.md, because every agent could
write that same file."
