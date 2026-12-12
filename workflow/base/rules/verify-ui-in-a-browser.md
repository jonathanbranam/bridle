---
id: verify-ui-in-a-browser
severity: must
roles: [manager, worker]
---
A task that changes what a user sees in a browser is not done until you have used it in a
browser. Start a throwaway site (own port, own data, own login: never the human's running
instance, never their database), log in, click through each acceptance item, and say in your
done message what you did and saw. Stop what you started, by pid. For a bridle project:
`bridle dev site up`; for another, the project's recipe (CLAUDE.md, "Verification").

- **The worker** does this before reporting done, one line per acceptance item. Take
  `playwright-cli` screenshots at about 390px and 1280px wide, each changed control in each of
  its states. Look at them and say what looks right or wrong, not only that it works. Name the
  files on the ticket thread. Bridle's ticket comments carry text only, so the files go in
  `$BRIDLE_WORKSPACE/screenshots/<ticket-id>/` (outside the repo and every worktree, so cleanup
  keeps them), and the thread names each path.
- **The manager** does it again before merging: click through from the branch yourself, and
  open and look at the screenshots. A done message without them is sent back.
- **Native over hand-built**: use a native element or the project's framework component (a real
  checkbox, not a letter X drawn in a span). A hand-rolled control needs a one-line reason in
  the ticket.
- **The browser tool**: outside a Node project use the global `playwright-cli` (0.1.25, installed;
  no install, no hunting for the `playwright-core` library, no whole-disk `find`, rule
  `no-whole-disk-search`). A Node project may have its own `npx playwright`. If it is missing,
  ask the human to install it (rule `missing-tools`); never skip the check.

Why: the human, 2026-10-05: "While building a UI, the agents need to be able to do this
as well to verify that tasks are actually working." And 2026-10-12: "definitely before
something's merged, somebody needs to be able to click around on the site." And 2026-12-12:
"UI work should be checking phone and desktop screenshot sizes ... As long as it's installed,
they should always be checked. If it's not installed, ask me to install it."
