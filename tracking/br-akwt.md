+++
id = "br-akwt"
title = "Units bridle writes capture transient PATH entries (fnm multishell), workers lose Node after restart"
kind = "fix"
state = "claimed"
created_at = "2026-12-12T00:42:15.480Z"
updated_at = "2026-12-12T00:53:53.874872Z"
created_by = "external:orchestrator@remus"
watchers = [
    "external:orchestrator@remus",
    "agent:unit-path",
]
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
