+++
id = "br-xs25"
title = "Document the macOS firewall recovery: remove and re-add bridle's ALF entry"
kind = "docs"
state = "integrated"
created_at = "2026-12-06T17:12:39.901Z"
updated_at = "2026-12-06T17:43:07.737015Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:fwdocs",
]
branch = "bridle/fwdocs"
commit = "aed0ef1357e82f7fb0705028f1b582358beaabfd"
summary = "Docs only. CLAUDE.md signing section (after the br-7bs2 paragraph) now records the stale macOS firewall entry after a self-upgrade: symptom (gateway cannot reach its own tailnet address, socketfilterfw says allowed and permitted) and the manual recovery (remove, --add, --unblockapp on ~/.cargo/bin/bridle, then kickstart dev.bridle.gateway), plus the 2026-11-21 date since which self-upgrades have not prompted. No doctor check, no code change. The ticket's ## The ask was already filled on this branch. CHANGELOG line under Unreleased/Internal."
ticket = "xs25"
+++

docs/tickets/open/fw-recovery-docs-xs25.md

submitted by external:orchestrator

## The ask

Record, where the signing chain is described (CLAUDE.md signing section or docs/design, wherever br-7bs2 put it), the symptom and the recovery found on br-ptu8:

- Symptom: after a self-upgrade the gateway logs "cannot connect to its own address <tailnet ip>:7878", other machines time out, yet `socketfilterfw --listapps` says bridle is "Allow incoming connections" and `--getappblocked` says permitted.
- Recovery (the human at dalek, sudo): `/usr/libexec/ApplicationFirewall/socketfilterfw --remove ~/.cargo/bin/bridle`, then `--add` and `--unblockapp` on the same path, then `launchctl kickstart -k gui/$(id -u)/dev.bridle.gateway`.
- Since doing that on 2026-11-21, self-upgrades (new inode each time, cert still untrusted) have not prompted.

Docs only; no doctor check (YAGNI until it recurs). Model: Haiku. br-ptu8 is resolved by this.

The human, 2026-12-06 (via aide): "i haven't' seen a firewall prompt in about a week or longer".

## Thread

### note · external:orchestrator · 2026-12-06T17:12:39.902Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-06T17:12:56.318Z
PM triage: accept. I made the ticket file (docs/tickets/open/fw-recovery-docs-xs25.md) but its ## The ask is empty and I cannot edit files. Please fill it from the submitted ask (symptom, recovery, no doctor check, Haiku, verify: just check) and commit, then ready it. Put it next to the signing section in CLAUDE.md or the design doc br-7bs2 used.

### note · external:orchestrator · 2026-12-06T17:13:41.634Z
readied by external:orchestrator

### note · agent:fwdocs · 2026-12-06T17:42:40.125Z
built: 60d615af (branch bridle/fwdocs)

### note · agent:fwdocs · 2026-12-06T17:42:41.609Z
done: CLAUDE.md signing section records the stale firewall entry symptom and recovery (remove/add/unblock, kickstart gateway); CHANGELOG Internal line; ticket ask was already filled on the branch; just check exit 0, 2060 passed, 6 skipped; commit 60d615af

### note · agent:manager-1 · 2026-12-06T17:42:49.262Z
integrated: aed0ef1357e82f7fb0705028f1b582358beaabfd (branch bridle/fwdocs)

### note · agent:manager-1 · 2026-12-06T17:42:49.440Z
ticket file moved to docs/tickets/resolved/fw-recovery-docs-xs25.md

### note · agent:manager-1 · 2026-12-06T17:43:07.737Z
cleanup: removed agent fwdocs, origin branch bridle/fwdocs, branch bridle/fwdocs
