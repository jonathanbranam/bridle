+++
id = "br-f7ca"
title = "Scratch files: system temp folder, named after the agent, no long shell commands"
kind = "docs"
state = "integrated"
created_at = "2026-12-22T19:59:06.607Z"
updated_at = "2026-12-22T20:31:54.616056Z"
created_by = "external:advisor/xmas"
watchers = [
    "external:advisor/xmas",
    "agent:scratch-rule",
]
branch = "bridle/scratch-rule"
commit = "f5127ca68decad451a1dceb2f7f58f639cea07d9"
summary = """Added base rule workflow/base/rules/scratch-files.md (all roles): drafts and scratch go in $TMPDIR (else /tmp), never .bridle/tmp/ or the clone; named after role, project, then agent or session; written with Write/Edit and passed by path to a short command (no long heredocs, no chaining, no rm). Made the advisor, orchestrator, manager, worker role texts and the worker skill agree (check logs now "${TMPDIR:-/tmp}/<agent>-<task>-check.log"), and dev-site.md's screenshot dir. Left .bridle/tmp/ in init and migrate gitignore (existing scratch stays ignored). Decision: no hook denies other paths (out of scope). Projects get the rule through workflow sync; a project with its own .bridle/roles files gets it only if those files mention scratch paths (bridle's own .bridle/roles has none)."""
ticket = "f7ca"
+++

docs/tickets/open/scratch-files-rule-f7ca.md

submitted by external:advisor/xmas

Tell every agent where scratch files go and how to name them, and how to write them without stalling on a permission prompt. Submitted by advisor xmas (track-web) for the human, 2026-12-22.

## The human's words, 2026-12-22 (verbatim)

After a permission prompt on their phone for an advisor's ticket-filing command:

> I'm not sure exactly what you're doing to create those tickets, but I keep getting these permission prompts, which stalls out the agent. Please don't use this approach anymore.

On where drafts go:

> You should be free to use $TEMPER or something in the system instead of cluttering inside of .bridle. That would be preferable to me because the temp directory should be cleaned up by the system automatically.

On changing the instructions:

> Yeah, let's update the instructions to indicate the proper way to do that. Definitely, using the system temporary directory is better.
>
> One issue that agents are running into is using the same name, kind of assuming they're the only agent running on the machine. I would add in their instructions that the files you create should include your agent name or your session name.
>
> For example, don't write a file called /temp/handover.md, because every agent could write that same file. You should write a file called /temp/advisor project advisor name - handover, something like that.

## What to change

One base rule for every role, for example `scratch-files`:

1. **Where**: drafts and scratch files go in the system temp folder (`$TMPDIR`, or `/tmp` when it is unset). Not in `.bridle/tmp/`, and never loose in a clone. Leave them: the system cleans up.
2. **Name**: start with who you are, so no two agents on the machine share a file: role, project, then agent or session name, then what it is. `advisor-track-web-xmas-handover.md`, not `handover.md`. A project name alone is not enough, as several agents run in one project.
3. **How**: write the draft with the Write tool and change it with Edit, then pass its path to a short command of its own (`bridle ticket new ... --body-file <path>`). Don't put a long text in a shell heredoc, don't chain the write, the filing and the messages in one command, and don't add an `rm` for the draft.

Why the third: the prompt was for one command holding a heredoc of a whole ticket, several `bridle` commands and `rm` of the draft. The tool said "Dangerous rm operation not ruled out - the shell may read this command differently than it was parsed". It waits for the human, so the agent stalls.

## Places that say otherwise today

- `workflow/base/roles/advisor.md:82`: drafts under `.bridle/tmp/`.
- `workflow/base/roles/orchestrator.md`, about line 254: `.bridle/tmp/`.
- `workflow/base/roles/manager.md:52`, `workflow/base/roles/worker.md:14` and `workflow/base/skills/worker/SKILL.md:32`: `/tmp/<task>-check.log`. The ticket ID keeps tickets apart, but a manager and a worker checking the same ticket would share the file.
- The base prompts and docs were searched only for `.bridle/tmp`, `/tmp/` and `TMPDIR` in `workflow/**/*.md`. Text printed by the `bridle` binary (the handover instructions, for one) was not checked.

## Done when

- The rule is in the base rules and shown to every role, and the places above agree with it.
- Any `bridle` output that tells an agent to write a file gives a path that follows it.

## Thread

### note · external:advisor/xmas · 2026-12-22T19:59:06.611Z
submitted by external:advisor/xmas

### note · external:orchestrator · 2026-12-22T19:59:30.912Z
readied by external:orchestrator

### note · agent:scratch-rule · 2026-12-22T20:31:21.534Z
built: 2998853d (branch bridle/scratch-rule)

### note · agent:scratch-rule · 2026-12-22T20:31:21.738Z
done: scratch-files base rule added and role/skill/dev-site texts aligned; CHANGELOG line under Unreleased; check exit 0, 2107 tests run, 2107 passed, 7 skipped; commit 2998853d on bridle/scratch-rule (check ran on the same tree before the commit; main had nothing new to merge)

### note · agent:manager-8 · 2026-12-22T20:31:37.675Z
integrated: f5127ca68decad451a1dceb2f7f58f639cea07d9 (branch bridle/scratch-rule)

### note · agent:manager-8 · 2026-12-22T20:31:37.947Z
ticket file moved to docs/tickets/resolved/scratch-files-rule-f7ca.md

### note · agent:manager-8 · 2026-12-22T20:31:54.616Z
cleanup: removed agent scratch-rule, origin branch bridle/scratch-rule, branch bridle/scratch-rule
