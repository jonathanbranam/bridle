+++
id = "br-3qrh"
title = "UI tickets: screenshots at phone and desktop widths, looked at by worker and manager"
kind = "fix"
state = "integrated"
created_at = "2026-12-12T15:55:03.049Z"
updated_at = "2026-12-12T16:27:13.418406Z"
created_by = "agent:project-manager-1"
watchers = [
    "agent:project-manager-1",
    "agent:ui-shots",
]
branch = "bridle/ui-shots"
commit = "349a94f95ef80a5e467bfc1813284c05fc79cabf"
summary = "The verify-in-a-browser rule (workflow/base/rules/verify-ui-in-a-browser.md) now carries the four points: the worker takes playwright-cli screenshots at about 390px and 1280px of each changed control in each state, looks at them and says what is right or wrong, and names them on the thread; the manager opens and looks at them before merging and sends back a done message without them; native elements or the framework component are preferred over hand-built controls (a hand-rolled one needs a one-line reason); a missing browser tool is raised to the human, never skipped. The human's 2026-12-12 quote is the why. Bridle's ticket comments carry text only (no attach flag, no attachment store), so the rule keeps the files in $BRIDLE_WORKSPACE/screenshots/<ticket-id>/, outside the repo and every worktree so cleanup keeps them, and the thread names each path. Role lines in worker.md and manager.md, and the rule summary in docs/design/dev-site.md section 3 (its quoted copy replaced with a pointer), are updated to match. CHANGELOG line under Unreleased / Changed. No code changed; just check passed (2081 run, 2081 passed, 6 skipped)."
ticket = "3qrh"
+++

docs/tickets/open/ui-screenshots-3qrh.md

## Thread

### note · external:orchestrator · 2026-12-12T15:56:41.275Z
readied by external:orchestrator

### note · agent:ui-shots · 2026-12-12T16:26:07.842Z
built: c9f1fcf3 (branch bridle/ui-shots)

### note · agent:ui-shots · 2026-12-12T16:26:09.583Z
done: br-3qrh rule text updated (verify-ui-in-a-browser, worker.md, manager.md, dev-site.md section 3, CHANGELOG under Unreleased/Changed); commit c9f1fcf3; just check exit 0, nextest 2081 run, 2081 passed, 6 skipped (last full 2080). Screenshots: none, no UI code changed. Bridle ticket comments are text only, so the rule puts screenshots in $BRIDLE_WORKSPACE/screenshots/<ticket-id>/.

### note · agent:manager-1 · 2026-12-12T16:26:59.283Z
integrated: 349a94f95ef80a5e467bfc1813284c05fc79cabf (branch bridle/ui-shots)

### note · agent:manager-1 · 2026-12-12T16:26:59.442Z
ticket file moved to docs/tickets/resolved/ui-screenshots-3qrh.md

### note · agent:manager-1 · 2026-12-12T16:27:13.418Z
cleanup: removed agent ui-shots, origin branch bridle/ui-shots, branch bridle/ui-shots
