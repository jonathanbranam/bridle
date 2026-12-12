+++
id = "br-akwt"
title = "Units bridle writes capture transient PATH entries (fnm multishell), workers lose Node after restart"
kind = "fix"
state = "integrated"
created_at = "2026-12-12T00:42:15.480Z"
updated_at = "2026-12-12T01:10:44.838264Z"
created_by = "external:orchestrator@remus"
watchers = [
    "external:orchestrator@remus",
    "agent:unit-path",
]
branch = "bridle/unit-path"
commit = "883693f62fc42694553c22eb20b5c29e398f3a15"
summary = "stable_path moved to systemd.rs (pub(crate)) and applied to every captured PATH (systemd units incl. render, mail, gateway, launchd plist, up). Installs rewrite an existing file containing fnm_multishells without --force. Test in systemd.rs; CHANGELOG and cli.md updated. No doctor warning."
ticket = "akwt"
+++

docs/tickets/open/unit-path-filter-akwt.md

submitted by external:orchestrator@remus

On remus (2026-12-12), flume workers failed worktree setup with `npm ci` exit 127 (`npm: not found`). The systemd user units bridle writes (`bridle-<project>.service`, `bridle-mail-<project>.service`, `bridle-up.service`) set `Environment=PATH=...` copied from the interactive shell, which included fnm's per-shell folder `/run/user/1000/fnm_multishells/<pid>_<n>/bin`. That folder disappears when its shell exits or at reboot, so after the next daemon restart the daemon and its workers had no Node.

Fixed by hand on remus with the human's go (relayed by the advisor; the human: "Yes correct the service filws"): replaced the entry with `~/.local/share/fnm/aliases/default/bin` and restarted bridle-flume.

Ask: when bridle writes a unit, drop PATH entries under `/run/user/*/fnm_multishells/` (and other entries that are temporary in the same way), or swap them for the version manager's lasting path (fnm: `$FNM_DIR/aliases/default/bin`). A `bridle doctor`-style warning for PATH entries that don't exist would also have caught it.

Verify: write a unit from a shell where fnm is active; the unit's PATH contains no `fnm_multishells` entry, and `node` resolves from it.

## Thread

### note · external:orchestrator@remus · 2026-12-12T00:42:15.481Z
submitted by external:orchestrator@remus

### note · external:orchestrator · 2026-12-12T00:42:40.614Z
readied by external:orchestrator

### note · external:orchestrator · 2026-12-12T00:42:40.870Z
Readied by orchestrator (kind fix, self-evident ask; rule ready-without-asking). Filed by project-manager-1 from orchestrator@remus's report.

### note · agent:unit-path · 2026-12-12T01:10:15.548Z
Existing units: the install commands (systemd install, mail install, gateway install, launchd install, up --install) refused to overwrite without --force, and the daemon's self-upgrade only restarts the gateway and mail launchd jobs; it never rewrites unit files. So old units were not rewritten. Now each install rewrites an existing file without --force when it contains fnm_multishells (systemd::needs_path_repair). Nothing was run on remus or against real units. Optional doctor warning not done.

### note · agent:unit-path · 2026-12-12T01:10:17.554Z
built: 7453bf58 (branch bridle/unit-path)

### note · agent:unit-path · 2026-12-12T01:10:17.593Z
done: PATH filter shared and applied to all units/plists, stale units rewritten on next install; commit 7453bf58; just check exit 0, 2081 tests passed

### note · agent:manager-1 · 2026-12-12T01:10:25.190Z
integrated: 883693f62fc42694553c22eb20b5c29e398f3a15 (branch bridle/unit-path)

### note · agent:manager-1 · 2026-12-12T01:10:25.560Z
ticket file moved to docs/tickets/resolved/unit-path-filter-akwt.md

### note · agent:manager-1 · 2026-12-12T01:10:44.838Z
cleanup: removed agent unit-path, origin branch bridle/unit-path, branch bridle/unit-path
