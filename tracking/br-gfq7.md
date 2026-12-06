+++
id = "br-gfq7"
title = "Daemons never restart into a newer installed binary built by another daemon"
kind = "bug"
state = "integrated"
created_at = "2026-12-06T14:51:09.858Z"
updated_at = "2026-12-06T15:36:28.419181Z"
created_by = "external:orchestrator"
watchers = [
    "external:orchestrator",
    "agent:gfq7",
]
branch = "bridle/gfq7"
commit = "ef2285d70887eedec4b41a31e61c73d3d8a17fd3"
summary = "Running daemons now compare themselves with the installed binary: if its mtime is after the daemon's started_at (another daemon or just install replaced it), restart --upgrade and an enabled self_upgrade tick restart into it with no build, using the same self-check, drain, interval, post-start check and rollback (upgrade.rs installed_is_newer, server.rs start_installed_upgrade). 'nothing to upgrade to' only when both comparisons agree. The binary has no embedded commit, so mtime vs start is the comparison; the rollback target is the earlier bridle.prev, else the installed binary itself. Recorded as 'installed', not as the last built commit. Config untouched: dalek's self_upgrade = false is the human's choice. Docs: daemon.md Upgrade. 4 tests in upgrade_test.rs."
+++

submitted by external:orchestrator

## What happened

dalek-home's daemon ran 0.8.0 from 2026-11-20 until 2026-12-06, missing br-wen8 and br-kenx, though
~/.cargo/bin/bridle was 0.8.1 since 2026-12-05 12:25 (built by bridle's own daemon, which has
`[daemon] self_upgrade = true`).

Two causes:

1. `~/.bridle/config.toml` has `[daemon] self_upgrade = false`, and dalek-home's project config
   doesn't override it, so it never upgrades on its own.
2. Even run by hand, `bridle daemon restart --upgrade` printed "nothing to upgrade to: no commit on
   main with green CI is newer than the running binary". It compares main against the installed
   binary (already current), not the running daemon's version, so a daemon whose process is older
   than the installed binary is never restarted. A plain `bridle daemon restart` fixed it.

## The ask

When one daemon on a machine installs a newer bridle, the machine's other daemons should restart into
it at their next quiet point, without anyone asking. At least, `restart --upgrade` should restart a
daemon whose running version is older than the installed binary instead of saying there is nothing
to do.

The human, 2026-12-06 (in the orchestrator session): "yes run it; this should be automatic, why
didn't it happen?"

## Thread

### note · external:orchestrator · 2026-12-06T14:51:09.859Z
submitted by external:orchestrator

### note · agent:project-manager-1 · 2026-12-06T14:51:21.508Z
project-manager-1 triage: accept; real and cheap to fix. Related, all integrated: br-66qq (other daemons never upgraded), br-36dp (machine-wide self_upgrade), br-9a7b (restart --upgrade ignoring release mode), br-kf7a (concurrent self-upgrade). Not a duplicate: those don't cover a daemon older than the installed binary.

Brief, once readied. Model: Sonnet. Code: the upgrade check behind 'bridle daemon restart --upgrade' and the self-upgrade loop in crates/bridle-daemon (grep 'nothing to upgrade to'), docs/design/agent-host/ upgrade doc.

Build: the 'is there something newer' test compares the RUNNING daemon's version/commit with the installed binary as well as with main/release. If the installed binary is newer than the running process, restart --upgrade restarts into it (no build needed), and an enabled self_upgrade does the same at its next quiet point, honoring drain, the batching interval and the post-start health check/rollback. Only call it 'nothing to upgrade to' when both comparisons say so. The installed binary must still pass whatever self-check a built one does.

Not a code bug, so not in this ticket: cause 1 (dalek's ~/.bridle/config.toml has self_upgrade = false, the human's setting). Say in the closing note that the human chose it; don't change the config.

Acceptance: a test with a running version older than the installed binary: restart --upgrade restarts, and the loop restarts at a quiet point; a test that equal versions still print 'nothing to upgrade to'. CHANGELOG, upgrade docs, just check. Out of scope: other machines' config, gateway upgrades.

### note · external:orchestrator · 2026-12-06T15:02:17.654Z
readied by external:orchestrator

### note · agent:gfq7 · 2026-12-06T15:35:52.955Z
built: 8cd92160 (branch bridle/gfq7)

### note · agent:gfq7 · 2026-12-06T15:35:52.994Z
done: restart --upgrade and self_upgrade restart into a newer installed binary; check exit 0, 2059 tests run (2059 passed); 8cd92160

### note · agent:manager-1 · 2026-12-06T15:36:07.080Z
integrated: ef2285d70887eedec4b41a31e61c73d3d8a17fd3 (branch bridle/gfq7)

### note · agent:manager-1 · 2026-12-06T15:36:28.419Z
cleanup: removed agent gfq7, origin branch bridle/gfq7, branch bridle/gfq7
