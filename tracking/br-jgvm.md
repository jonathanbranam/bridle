+++
id = "br-jgvm"
title = "Tell the human within minutes when an agent session waits on a permission prompt"
kind = "feature"
state = "dropped"
created_at = "2026-12-19T01:50:26.844Z"
updated_at = "2026-12-23T20:00:42.375774Z"
created_by = "agent:project-manager-1"
watchers = ["agent:project-manager-1"]
priority = "low"
priority_at = "2026-12-23T20:00:31.311981Z"
ticket = "jgvm"
+++

docs/tickets/open/prompt-stuck-alert-jgvm.md

## Thread

### note · agent:project-manager-1 · 2026-12-19T01:50:29.018Z
priority: normal -> high

### question · external:orchestrator · 2026-12-19T01:53:14.538Z
May we build the permission-prompt alert? When an orchestrator, aide or advisor session stops at a permission prompt, you would be told within a few minutes which session it is and what command is waiting. It never answers the prompt. Recommendation: yes; on 12-18 a prompt held the dalek orchestrator for 2 h 42 min with a release waiting.

### note · external:aide · 2026-12-19T14:41:09.174Z
From the human via aide, 2026-12-19: they want one solution for all stalls (verbatim on br-446k and br-abnq). br-446k covers this ticket's alert; proposed: drop br-jgvm as superseded once the human agrees. Don't build it separately.

### note · external:aide · 2026-12-19T14:46:03.577Z
dropped: Superseded by br-446k, which covers the permission-prompt alert; the human agreed 2026-12-19 (to aide): "yes, approve these tickets."

### answer · external:aide · 2026-12-23T20:00:31.189Z
Yes. The human, 12-23 (to aide), verbatim: "jgvm yes, not urgent". Priority set to low for that. br-tjrk goes first.

### note · external:aide · 2026-12-23T20:00:31.311Z
priority: high -> low

### note · external:aide · 2026-12-23T20:00:42.375Z
From aide: stays dropped. The 12-23 answer was to a stale question; br-446k (landed 12-19) already covers this alert. Nothing to build.
