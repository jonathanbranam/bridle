---
id: br-f7ca
title: "Scratch files: system temp folder, named after the agent, no long shell commands"
kind: docs
created: 2026-12-22
created_by: agent:project-manager-1
repos: [bridle]
changes: []
specs: []
blocked_by: []
related: []
resolved: 2026-12-22T20:31:37Z
---

## The ask

The human, 2026-12-22 (via advisor xmas, track-web), verbatim: 'I'm not sure exactly what you're doing to create those tickets, but I keep getting these permission prompts, which stalls out the agent. Please don't use this approach anymore.' 'You should be free to use $TEMPER or something in the system instead of cluttering inside of .bridle. That would be preferable to me because the temp directory should be cleaned up by the system automatically.' 'let's update the instructions to indicate the proper way to do that. Definitely, using the system temporary directory is better. One issue that agents are running into is using the same name, kind of assuming they're the only agent running on the machine. I would add in their instructions that the files you create should include your agent name or your session name. For example, don't write a file called /temp/handover.md, because every agent could write that same file.'

Add one base rule for every role (e.g. workflow/base/rules/scratch-files.md), short:
1. Where: drafts and scratch files go in the system temp folder ($TMPDIR, or /tmp when unset), never in .bridle/tmp/ and never loose in a clone. Leave them; the system cleans up.
2. Name: start with who you are (role, project, agent or session name, then what it is), e.g. advisor-track-web-xmas-handover.md, not handover.md. A project name alone is not enough.
3. How: write the draft with the Write tool, change it with Edit, then pass its path to a short command of its own (bridle ticket new ... --body-file <path>). No long text in a shell heredoc, no chaining the write, the filing and the messages in one command, no rm of the draft. Why: a one-command heredoc of a whole ticket plus several bridle commands plus rm raised 'Dangerous rm operation not ruled out', which waits for the human and stalls the agent.

Make the places that say otherwise agree: workflow/base/roles/advisor.md (~line 82, .bridle/tmp/), orchestrator.md (~line 254, .bridle/tmp/), manager.md (~52), worker.md (~14) and workflow/base/skills/worker/SKILL.md (~32), which use /tmp/<task>-check.log (a manager and a worker on one ticket would share it). Search workflow/**/*.md and also the text the bridle binary prints (e.g. the handover instructions in crates/) for .bridle/tmp, /tmp/ and TMPDIR; any output that tells an agent to write a file must give a path that follows the rule.

Migration: base rules and role text reach projects through the normal workflow sync; no project files change; say in the done note how a project with its own .bridle/roles files gets it (only bridle's own repo has one).
Check: just check passes; CHANGELOG line. Model: Haiku. Out of scope: a hook that denies other paths.
