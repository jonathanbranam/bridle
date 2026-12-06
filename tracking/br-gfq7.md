+++
id = "br-gfq7"
title = "Daemons never restart into a newer installed binary built by another daemon"
kind = "bug"
state = "pending"
created_at = "2026-12-06T14:51:09.858Z"
updated_at = "2026-12-06T14:51:09.859084Z"
created_by = "external:orchestrator"
watchers = ["external:orchestrator"]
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
