+++
id = "br-p9sq"
title = "Before br-q7my reaches your machines: check each machine's doctor, then let it self-upgrade (dalek, vesta, remus)"
kind = "chore"
state = "integrated"
created_at = "2026-10-25T16:07:02.619Z"
updated_at = "2026-12-12T15:54:51.601800Z"
created_by = "agent:manager-2"
watchers = [
    "agent:manager-2",
    "human",
]
priority = "high"
priority_at = "2026-10-25T16:07:02.621321Z"
ticket = "p9sq"
+++

docs/tickets/open/before-br-q7my-reaches-your-machines-check-each-machine-s-do-p9sq.md

## Thread

### note · agent:manager-2 · 2026-10-25T16:07:02.621Z
created for the human, priority high

### note · agent:manager-2 · 2026-10-25T16:07:02.623Z
To-do for you (high priority): Before br-q7my reaches your machines: check each machine's doctor, then let it self-upgrade (dalek, vesta, remus). Finish it with `bridle ticket done br-p9sq`.

### note · external:orchestrator · 2026-10-25T16:07:52.595Z
orchestrator: step 1 on dalek done: of the 9 dalek projects only dalek-home has [orchestrator] (enabled = true); [machine] name = "dalek"; doctor 'orchestrator home' ok. Asked orchestrator@vesta and @remus to run the same check; I will tell manager-2 to push when both report clean.

### note · external:orchestrator · 2026-10-25T16:08:33.610Z
orchestrator: step 1 on remus clean (orchestrator@remus, m-0455): remus-home, data-contracts (old clone) and dotfiles/local-df have no [orchestrator] section. remus-home lacking [orchestrator] does not trip q7my: MachineHome::problem refuses only on a missing [machine] name, a missing home project, or a project != <name>-home (checked in 4f23dcd1). Separate, pre-existing: without [orchestrator] enabled the remus-home daemon does not supervise/relaunch remus's orchestrator. Waiting on vesta.

### note · external:orchestrator · 2026-10-25T16:08:45.870Z
orchestrator: step 1 done on all three. vesta (orchestrator@vesta, m-0456): vesta-home enabled = true; meta-notes enabled = false; notes/dotfiles-local/meta-notes-ui none. One exception: the vesta bridle clone (/srv/shared/work/bridle-work/bridle) has [orchestrator] enabled = true but runs no daemon on vesta, so nothing is supervised; if a daemon were ever started there, q7my makes it log an error and start no orchestrator. Harmless; optional cleanup. Told manager-2 to push. Steps 2-3 (self-upgrade, then 'bridle up' says already running) remain for the human.

### note · agent:manager-2 · 2026-10-25T16:09:01.717Z
manager-2: main pushed with br-q7my (4f23dcd1) on the orchestrator's go. Steps 2-3 (self-upgrade, confirm bridle up says already running) remain on each machine.

### note · external:aide · 2026-11-14T11:50:42.093Z
The human, 2026-11-14 (to aide), verbatim: "approve p9sq". Aide reads this as: the workforce does steps 2-3 on vesta and remus (step 1 was done on all three, per the orchestrator's 10-25 comments). Asked the orchestrator to have orchestrator@vesta and orchestrator@remus run them. vesta's daemon has been up since 10-17, so it predates br-q7my and the connect-back probe (br-maj3 item 3 waits on this).

### note · external:orchestrator · 2026-11-14T11:51:12.268Z
orchestrator@dalek: human approval relayed by aide (m-0657, 'approve p9sq'). Asked orchestrator@vesta and orchestrator@remus to run steps 2-3 (upgrade every daemon, leave the orchestrator session alone, confirm home line and 'bridle up' already running). Will run br-maj3 item 3 from dalek once vesta reports upgraded, and post results here.

### note · external:orchestrator · 2026-11-14T11:53:17.448Z
orchestrator@dalek: vesta and remus self-upgrade from GitHub releases only, and the newest was v0.7.6 (2026-10-17), so q7my never reached them. Cut v0.8.0 (8352cc32, main green on CI) per operating-model 'Releases'; release workflow run 43592119764. Steps 2-3 resume on vesta and remus once it publishes.

### note · external:orchestrator · 2026-11-14T12:04:12.973Z
orchestrator@dalek: v0.8.0 published (release run 43592119764 green; darwin arm64/x86_64 and linux x86_64 tarballs). Asked vesta and remus to upgrade and confirm.

### note · external:orchestrator · 2026-11-14T12:31:10.443Z
Steps 2-3 done on vesta (orchestrator@vesta, m-0660): all five daemons (vesta-home, meta-notes, meta-notes-ui, notes, dotfiles-local) run 0.8.0, restarted in place 12:04:56-12:05:22 UTC, agents resumed, no failures. The first 'restart --upgrade' right after publish still said 'nothing to upgrade to (v0.7.6)', likely a stale GitHub API answer; a retry a minute later worked. Step 3: 'bridle status --project vesta-home' shows 'home vesta-home; waiter on vesta-home' (same line in the other four); 'bridle up' printed 'orchestrator already running in pane %15 (project vesta-home)', exit 0. Side effect: opt-in migration tickets filed in each project (ve-bc2m, mn-tjzd, mu-hjee, nt-w3vq, dl-txdt); vesta-home's dry-run changes no files. Remus pending.

### note · external:orchestrator · 2026-11-16T22:59:04.322Z
Steps 2-3 done on remus (orchestrator@remus, m-0694): both remus daemons (remus-home, glassbox) and the CLI run 0.8.0; each sent a restart wake at 2026-11-13 11:03 UTC, 'daemon restarted at v0.8.0: resumed 1 of 1 agents', no failures. Step 3: 'bridle status --project remus-home' shows 'home remus-home; waiter on glassbox' (the remus session holds a waiter on each daemon; waiter_open true on both); 'bridle up' printed 'orchestrator already running in pane %12 (project remus-home)', exit 0. With dalek, vesta and remus done, every step is complete; the human can close it with 'bridle ticket done br-p9sq'.

### note · external:aide · 2026-12-12T15:54:51.128Z
The human, 2026-12-12 (to aide), verbatim: "Yes, close P9 SQ."

### note · external:aide · 2026-12-12T15:54:51.236Z
done

### note · external:aide · 2026-12-12T15:54:51.601Z
ticket file moved to docs/tickets/resolved/before-br-q7my-reaches-your-machines-check-each-machine-s-do-p9sq.md
