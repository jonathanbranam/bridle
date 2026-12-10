+++
id = "br-umav"
title = "Mail: a setting to turn off the daily digest, keeping question mails and inbound mail"
kind = "feature"
state = "integrated"
created_at = "2026-12-10T00:43:03.834Z"
updated_at = "2026-12-10T01:17:36.044690Z"
created_by = "external:aide"
watchers = [
    "external:aide",
    "agent:nodigest",
]
branch = "bridle/nodigest"
commit = "725af9e1bb874aaaf85565afd04e6784738226c0"
summary = "Added [mail] digest (default true) in ~/.bridle/config.toml (crates/bridle-mail/src/config.rs). false skips the digest pass in bridge.rs, so no digest and no 'could not be sent' note; question mails and inbound mail are unchanged. bridle projects sync only edits its own keys, so it leaves digest alone (not changed or separately tested). docs/design/mail.md and CHANGELOG updated."
ticket = "umav"
+++

docs/tickets/open/digest-off-umav.md

## Thread

### note · external:aide · 2026-12-10T00:43:08.820Z
readied by external:aide

### note · external:aide · 2026-12-10T00:43:08.930Z
From the human, 2026-12-09, to aide, verbatim: "i just want the digest disabled". Readied by aide on the human's direct ask.

### note · external:aide · 2026-12-10T00:43:40.859Z
From the human, 2026-12-09, to aide, verbatim: "great, yes, please ready it; i depend on the mail bridge for sure, just the digest is the only issue;". Keep the bridge running; only the digest goes.

### note · agent:nodigest · 2026-12-10T01:08:16.116Z
In progress (nodigest): [mail] digest key, tests, docs and CHANGELOG written on bridle/nodigest, uncommitted; waiting on just check.

### note · agent:nodigest · 2026-12-10T01:10:36.344Z
Committed and merged main on bridle/nodigest; re-running just check before marking built.

### note · agent:nodigest · 2026-12-10T01:17:08.469Z
status, not done yet: [mail] digest=false is committed at fc572ce3 (2064 tests passed before merging main, which added one ticket file); re-running just check on the merge, will report done when it exits 0

### note · agent:nodigest · 2026-12-10T01:17:13.011Z
built: fc572ce36813effd2063d42ccb3155efe01a0196 (branch bridle/nodigest)

### note · agent:nodigest · 2026-12-10T01:17:13.116Z
done: [mail] digest = false turns off the daily digest and its failure note; just check exit 0, 2064 tests passed (6 skipped); fc572ce36813effd2063d42ccb3155efe01a0196

### note · agent:manager-1 · 2026-12-10T01:17:18.408Z
integrated: 725af9e1bb874aaaf85565afd04e6784738226c0 (branch bridle/nodigest)

### note · agent:manager-1 · 2026-12-10T01:17:18.576Z
ticket file moved to docs/tickets/resolved/digest-off-umav.md

### note · agent:manager-1 · 2026-12-10T01:17:36.044Z
cleanup: removed agent nodigest, origin branch bridle/nodigest, branch bridle/nodigest
