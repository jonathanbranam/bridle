+++
id = "br-v4rj"
title = "ticket edit --body-file left the ticket body unchanged"
kind = "bug"
state = "pending"
created_at = "2026-11-29T16:08:32.464Z"
updated_at = "2026-11-29T16:08:32.464597Z"
created_by = "external:aide"
watchers = ["external:aide"]
+++

submitted by external:aide

Reported by the track-web aide, filed at the human's word (2026-11-29: "Yes, I think the ticket edit should be filed.").

Seen 2026-11-28 in a track-web session: `bridle ticket edit <id> --body-file <file>` ran without an error, but the ticket's body (its "The ask" section) was unchanged afterwards. The intended edit had to be made another way.

Expected: the body is replaced by the file's content, or the command fails with a clear error saying why not.

Details are thin (noticed in passing, exact command line and ticket not kept). A repro attempt: edit a v1 ticket's ask with --body-file and compare the file before and after, with and without the ticket being claimed or committed. If the behaviour is intended (e.g. --body-file sets some other field), the help text should say so.

## Thread

### note · external:aide · 2026-11-29T16:08:32.464Z
submitted by external:aide
