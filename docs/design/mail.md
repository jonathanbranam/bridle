# Mail

> **Status (checked 2026-10-03):** Built and in use: `bridle mail run` (`crates/bridle-mail`): inbound from S3, outbound questions and the daily digest through SES, signed replies, following the owner, "got it" replies; it runs only on a machine whose `~/.bridle/config.toml` has `[mail]`, started by hand or as a service with `bridle mail install`

`bridle mail run` is bridle's email bridge (ticket rs7p, which holds the design and the human's
answers): inbound mail from S3, then outbound question mails and a daily digest through SES. It lives in the `bridle-mail` crate so the AWS SDK and the parsing of untrusted MIME stay
out of the daemon. It holds an `external:mail` token (mint one, put it in `credentials.toml`, run
with `BRIDLE_AS=mail` or `--token`) and only calls `POST /v1/messages`.

Mail follows the project's owner (see "Following the owner" below); "got it" replies go back to the sender.

## Running it as a service

`bridle mail install [--force]` (project from `--project` or the working directory) writes a
LaunchAgent (`~/Library/LaunchAgents/dev.bridle.mail.<project>.plist`, macOS) or a systemd user
unit (`~/.config/systemd/user/bridle-mail-<project>.service`, Linux) that runs
`bridle --project <project> mail run` with `BRIDLE_AS=mail` and `HOME` set (so the AWS chain finds
`~/.aws/credentials`), at login/boot, restarting on a crash only, logging stdout and stderr to
`~/.bridle/mail-<project>.log`. One service per project. It prints the load commands (and, on
Linux, `sudo loginctl enable-linger <user>`) and never runs them; it refuses to overwrite without
`--force`, and refuses when `[mail]` is missing or invalid or the `mail` token for the project is
not in `credentials.toml`. `bridle mail uninstall` removes the file and prints the unload command.

Upgrades: `bridle mail run` checks every 30 s whether the `bridle` binary file changed (a `just install`, the daemon's build self-upgrade, or the release self-upgrade all replace it). Under its launchd or systemd unit it then exits non-zero so the unit restarts it onto the new binary; run by hand it execs the new binary in place. The same mechanism as the gateway's. The digest's task list is decoded ticket by ticket: one with a kind or state this build doesn't know is skipped (a warn names it) and the rest are listed. A digest that can't be mailed is also told to the human as a note from `external:mail`, at most once a day, and retried on the next poll.

Stalls (br-mfcj): every S3 list, get and delete is bounded to 60 s (`TimeoutStore`), so a stalled stream is an error on the failure path below and the loop moves on to the next poll. Watchdog: when no poll has succeeded for 5 x `poll_secs`, `bridle mail run` logs why and exits non-zero, and the unit's restart-on-failure brings it back. It runs beside the poll loop, not between polls, so a hang anywhere in a poll (a sink call or the outbound feed, not only S3) is caught too (br-zwup). The units already restart on a crash, so no `bridle mail install` re-run is needed; the new binary is picked up by the usual upgrade restart.

Logging: `bridle mail run` logs to stderr (the service log above) with the `RUST_LOG` filter, info by default. A failure that repeats every poll (`mail poll`, `mail outbound`, or one object) logs once at warn, repeats at debug, and one info line when it clears.

## Config

`[mail]` in `~/.bridle/config.toml` (the daemon accepts and ignores it). AWS credentials come from
the standard AWS chain, never from bridle's files.

| Key | Default | Meaning |
|---|---|---|
| `bucket` | required | the S3 bucket SES writes to |
| `prefix` | `inbound/` | the receipt rule's key prefix |
| `region` | AWS default | |
| `domain` | `dev.branam.us` | only recipients on this domain count |
| `allow` | required | addresses and `@domains`; a domain entry still needs DMARC pass for that domain |
| `projects` | none | every project name mail may go to, on any machine; the bridge of the first one answers mail to any other name. Derived, not hand-kept: `bridle projects sync` sets it to `bridle` plus every `[projects]` name, the same on every machine (no per-project opt-out). A machine opts out as a whole with `[machine] mail = false` (never synced): it runs no bridges, and its projects' mail waits in the bucket ("Following the owner") |
| `not_delivered_after_secs` | 3600 | how long mail may wait for its project's owner before the sender is told |
| `max_body_chars` | 20000 | longer bodies are cut and marked |
| `max_attachment_bytes` | 1048576 | per attachment |
| `poll_secs` | 30 | |
| `to` | `dev@branam.us` | where question mails and the digest go (SES sandbox: a verified address) |
| `digest` | `true` | `false` sends no daily digest (nor its failure note); question mails and inbound mail are unchanged. Per machine: `bridle projects sync` leaves it alone |
| `digest_at` | `06:30` | the digest's time, `HH:MM` in US Eastern (America/New_York), whatever the bridge machine's zone |

## Behaviour

The bridge serves one project: `--project`, or the project of the workspace it runs in. Each poll
lists the prefix and, per object:

1. Recipient `<project>@domain` or `<project>+t-<task>@domain` (To, Cc, or the `for <addr>` of a
   `Received` header, which is how a BCC arrives). Anything else is another bridge's: left
   untouched, with one info log line (key, from, subject).
2. Accepted only if all hold: the topmost `Authentication-Results` stamped `amazonses.com` says
   `dmarc=pass` for the From domain; the From address is on `allow`; `X-SES-Spam-Verdict` and
   `X-SES-Virus-Verdict` are `PASS`; not an auto-reply or bounce (`Auto-Submitted` other than `no`,
   `Precedence` bulk/junk/list/auto_reply, null `Return-Path`, `X-Autoreply`, mailer-daemon/postmaster).
   Otherwise dropped silently and logged; the object stays for the bucket's lifecycle rule and isn't
   fetched again until the bridge restarts.
3. The note is `via email from <from> (SES message <id>)`, the subject, and the new text (quoted
   history and signature stripped, HTML converted to text, capped). `.md`, `.txt` and `text/*`
   attachments up to the cap are written to `<workspace>/.bridle/inbox/mail/<id>/<name>` and listed
   by path; others are dropped and listed as dropped.
   Forwards are kept whole (m38a): every inline text part is used; text from a "Begin forwarded
   message:" or "---------- Forwarded message" line on is not stripped; an attached `message/rfc822`
   part is appended under a "---------- Forwarded message ----------" line with its From, Date,
   Subject and To and its text (not saved as a file).
   Text attachments (`text/*`) are also inlined (257v), each under a "---------- Attachment: <name>
   ----------" line after the body, cut at 100 KB per part with a "[truncated ...]" marker, whatever
   the file-saving cap says. Images and other binary parts are not inlined (one debug line).
4. Sent to `external:aide` while the project's aide is running (below), else `external:orchestrator`; with a task address, as a note on that
   task's thread (`task`). The object is deleted only after the daemon accepted it, so a down
   daemon just means a retry on the next poll.

Tests use `FakeStore` and a recording sink: nothing touches AWS or a daemon.

## Outbound

Each pass, after the inbound poll, the bridge reads the human's inbox through the daemon
(`GET /v1/messages?to=human`) and sends through SES (`ses:SendEmail`, same AWS chain and `region`),
from `<project>@domain`, to `[mail] to`. Nothing is mailed except:

- **Questions**, once each, as they arrive (unread, unanswered `question` messages). Subject
  `[bridle/<project>] <agent>: <first line>`; the body is the question text (capped at
  `max_body_chars`) and a footer. The mailed ids are kept in `<state dir>/mail/questions`, so a
  restart doesn't repeat them; a failed send is retried next pass.
- **One digest a day** (unless `digest = false`), the first pass at or after `digest_at` on a day with no digest yet
  (`<state dir>/mail/digest` holds the date; a bridge started late sends it at once). It lists the
  open questions, the task questions, the other unread inbox items (blockers and decisions), task
  counts by state, the claimed tasks, and the tickets merged in the last week. Notes and answers
  are never mailed on their own. Each item carries its times in US Eastern (real
  America/New_York, DST included, even on a UTC host), `created Thu Oct 15 7:00 AM`, plus `updated ...` when the
  last activity is a minute or more later. Within each section items are grouped under Today,
  Yesterday, Last week (2 to 7 days back) and Older by their last activity (empty groups are left
  out), newest first. An inbox item whose whole text is a bare "message sent" and that has no
  reply link or incident is dropped: it says nothing and points nowhere (br-bft2).

Mail isn't confidential and crosses several systems, so outbound carries the question text, ids,
titles and counts only: no tokens, and no diffs or transcripts.

### Replies

`Reply-To` is `<project>+r-<msgid>.<tag>@domain`. The tag is the first 96 bits of
HMAC-SHA256(machine key, `<project>\n<msgid>`); the key is 32 random bytes in
`~/.bridle/mail.key` (mode 0600, created on first run). The tag binds a reply to that one
question; it isn't secret, since the address is in the mail. Authentication is still the allowlist
plus DMARC, as for any inbound mail.

A reply that passes those checks is sent to the agent that asked, as an `answer` with
`reply_to: <msgid>`, with the usual `via email from <from> (SES message <id>)` note as the body.
It is rejected and logged (silently to the sender, and not fetched again) when the tag doesn't
verify, or when the question is no longer open (already answered or read): a replay. The question
is marked read only when the answer arrives. For the answer to close the question as the human's,
`external:mail` must be in `[messages] answer_for_human`; the thread then shows the
answer from `external:mail` with the SES message id, i.e. the audit trail of the channel.

## Following the owner

Every machine may run a bridge for the projects it has; all read the same bucket.

- **Ownership.** A bridge takes its project's mail only while this machine owns the project: the
  host in `<workspace>/.bridle/state/owner.toml` (hw6c) is one of this machine's names (`[machine] name`, then `hostname`: the
  daemon's `owner_names`), or there is no record. Otherwise the mail is left in the bucket for the owner.
- **Waiting mail.** Mail this bridge can't deliver (not the owner, or the daemon won't take it)
  is timed from when the bridge first saw it (in memory, so a restart restarts the clock). After
  `not_delivered_after_secs` the allowlisted sender gets one reply, `not delivered yet: no machine
  is running <project>`, and the mail stays for the owner. The notified keys are in
  `<state dir>/mail/notified`.
- **Unknown names.** Mail from an allowlisted, DMARC-passing sender to a name that is no project
  gets a reply listing the valid ones (`projects` plus the bridge's own), and the object is
  deleted. Only the bridge of the first name in `projects` answers, so several bridges don't
  each reply; strangers get nothing.
- **Aide liveness.** The bridge asks the project's daemon (`GET /v1/sessions`, what `bridle
  status` lists under `sessions`) whether a session with identity `aide` is registered; the daemon
  drops a session whose process is gone. Running: mail goes to `external:aide`, which needs no
  special waiter (its `bridle agent wake` ends on any message); otherwise, or when the daemon
  can't answer, to `external:orchestrator` (until the orchestrator goes machine-wide, then
  revisit). The aide role says to answer with `got it` (below). br-843g replaced the unnamed advisor's pid
  file and its mail-only waiter.
- **"Got it".** Each delivered message id is kept with its sender in `<state dir>/mail/senders`. A
  message to `external:mail` with `reply_to` set to that id (the recipient's `bridle send
  external:mail "got it: ..." --reply-to <id>`) is emailed to the sender as `Re: <subject>` from
  `<project>@domain` and marked read.
