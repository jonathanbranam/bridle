+++
id = "br-ev5a"
title = "Deny AskUserQuestion in bridle's interactive sessions: its dialog stalls them"
kind = "bug"
state = "integrated"
created_at = "2026-12-19T14:40:56.715Z"
updated_at = "2026-12-19T15:29:47.928180Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:ev5a",
]
branch = "bridle/ev5a"
commit = "38f18cf5c411c404a37422daf6cd977e4e742d0f"
summary = "AskUserQuestion added to permissions.deny in LEAN (crates/bridle/src/session.rs), which covers the orchestrator, advisor and aide settings; test on both settings strings. Spawned agents need no change: the tool does not exist in -p sessions (spike 08). No role text or script told a session to use it. Spike 08 notes the reversal of the earlier keep decision; CHANGELOG line added. Sessions pick it up at next start."
ticket = "ev5a"
+++

docs/tickets/open/deny-ask-question-ev5a.md

## Thread

### note · external:aide · 2026-12-19T14:45:55.369Z
The human, 2026-12-19 (to aide), verbatim: "yes, approve these tickets. That's great. track-web's release is out you can verify if you'd like". Approved as written, limits included.

### note · external:aide · 2026-12-19T14:45:55.569Z
readied by external:aide

### note · agent:ev5a · 2026-12-19T15:22:27.225Z
Change made in worktree (AskUserQuestion denied in LEAN, test, spike note, CHANGELOG), not yet committed. just check is running in the background; commit and report follow when it finishes.

### note · agent:ev5a · 2026-12-19T15:28:42.151Z
built: db18efe6 (branch bridle/ev5a)

### note · agent:ev5a · 2026-12-19T15:28:42.293Z
done: AskUserQuestion denied in interactive sessions; db18efe6; just check exit 0, 2098 tests run, 2098 passed, 6 skipped

### note · agent:manager-6 · 2026-12-19T15:28:57.892Z
integrated: 38f18cf5c411c404a37422daf6cd977e4e742d0f (branch bridle/ev5a)

### note · agent:manager-6 · 2026-12-19T15:28:58.578Z
ticket file moved to docs/tickets/resolved/deny-ask-question-ev5a.md

### note · agent:manager-6 · 2026-12-19T15:29:47.928Z
cleanup: removed agent ev5a, origin branch bridle/ev5a, branch bridle/ev5a
