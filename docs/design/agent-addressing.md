# Agent addressing

Status: built (br-v6zn design). **Built** (br-yrd3): "Sending" and "Unknown, ambiguous and
old addresses", with "The rule". **Built** (br-rvqg): "What a message carries", "Receiving" and
"Replying". **Built** (br-xgrr): "Receipts and notices", and the sender's project on ticket thread
entries and watchers. **Built** (br-x6s4): "Mentions and visitors", which completes this page.
br-jehw (ticket commands with `--project`) is independent. In examples, **today** meant what the
code accepted when this was designed and **new** what had to be built.

Each section says which ticket builds it, and a build reads "The rule" plus its own sections:

| Sections | Ticket |
|---|---|
| Sending; Unknown, ambiguous and old addresses | br-yrd3 |
| What a message carries; Receiving; Replying | br-rvqg (the wire change) |
| Receipts and notices | br-xgrr |
| Mentions and visitors | br-x6s4 |

br-xgrr needs the sender's project from "What a message carries", and br-yrd3 the address form
only.

## The rule

An agent's address is `<name>@<project>`.

- `<name>`: an agent (`manager-9`), a session (`aide`, `advisor`, `advisor/finale`,
  `orchestrator`), `human`, `mail`, `system`, or `role:<role>` (every live agent of the role).
- `<project>`: the registry name of the project whose daemon the recipient **listens on**. A
  project has one owning machine and `[projects]` maps it, so the project alone finds the daemon.
- No machine name, ever. A machine may be shown beside an address as information.
- Bridle prints the address without `external:` or `agent:`, and accepts it with or without.
- A bare `<name>` means "on my own project", except `orchestrator` (below).

| Who | Address (new) | What works today |
|---|---|---|
| a session or agent here | `aide@bridle`, or `aide` | `bridle send aide ...` |
| one in another project | `advisor/finale@notes` | `bridle send external:advisor/finale --project notes ...` |
| the orchestrator | `orchestrator@<host>-home`, e.g. `orchestrator@dalek-home` | `bridle send external:orchestrator --project dalek-home ...` |
| the human | `human@notes` (that project's human inbox) | `bridle send human --project notes ...` |
| the mail bridge | `mail@bridle` | `bridle send external:mail ...` |
| bridle itself | `system@notes` (sender only, never a recipient) | shown as `system` or `system@<machine>` |

Project does not depend on machine: moving a project changes no address. A project named
`<host>-home` has a machine name inside it; that is its name, not a machine suffix.

## Sending

Built by br-yrd3.

```
bridle send manager-9 "..."                              # this project (today)
bridle send advisor/finale@notes "..."                   # another project (new)
bridle send orchestrator@dalek-home "..."                # the orchestrator (new)
bridle send human@notes "..."                            # a project's human (new)
bridle send external:advisor/finale --project notes "..."  # same as line 2 (today)
bridle agent status advisor/finale@notes                 # (new)
bridle ticket watch br-v6zn --project bridle             # unchanged (today)
```

- `name@project` is accepted wherever a command takes an agent: `send`, `agent status`,
  `message list --for`, `ticket ask --to`, `--watcher` (new).
- `--project P` keeps working and means the same as `@P`. Both, naming different projects, is an
  error. With `--reply-to`, `--project` is not a destination (br-n8eg, today).
- A plain send goes to the named project and nowhere else (see "Old `name@machine`" below).
- It does not matter which machine or checkout you type it from. Mail to another daemon goes
  through your own daemon's outbox or, if you hold a token for the target, straight to it
  (br-2msq, today). Both must deliver the same thing, including the sender's project.
- **The orchestrator** is one per machine and lives in that machine's home project. Its waiter
  may be on another project; `orchestrator@<host>-home` must reach it anyway (br-dg5g, today
  for `external:orchestrator`). Bare `orchestrator` from a project that is not the home is
  refused, naming the right address (today it names `--project <home>`).

## What a message carries

Built by br-rvqg.

The one change everything else rests on: **every message records its sender's project**, the one
the sender listens on (new).

- Forwarded mail already records a project (`forwarded_in.origin_daemon`, today). A direct send
  records none: the daemon sees only the token, so track-web's aide arrives on `dalek-home` as a
  local `external:aide`. That is how m-1896 lost its sender.
- The CLI states the sender's project on every request (a header, like the advisor name's). The
  daemon stores it with messages, ticket thread entries and watchers. It is a label, not proof.
- Which project that is, first match wins:
  1. **The session's home project**, fixed when the session is launched or the agent spawned (for
     an agent, its daemon's project). Setting `BRIDLE_PROJECT` on one command, the checkout it is
     typed in and `--project` never change it (new: a value of its own, not `BRIDLE_PROJECT`).
  2. With no launched session, the project of the checkout the command is typed in.
  3. Otherwise none.
- **The orchestrator** is always recorded and printed as `orchestrator@<host>-home`, its
  machine's home project, whatever its environment, checkout or waiter says.
- A session whose waiter is on a project other than its home is still recorded as its home.
  Only the orchestrator's mail follows its waiter (br-dg5g, today). Any other session's mail
  waits in its home project's inbox, and the sender gets `no waiter open for <address>`.
- The stored principal ids (`external:aide@vesta`) stay as they are internally. Only what is
  typed and printed changes.

## Receiving

Built by br-rvqg.

Every place a delivered message is shown gives the sender as `name@project` (new). Unless the
sender is `system`, it also gives a reply command that works as pasted, from any checkout:

```
[bridle message m-0042 from aide@track-web]                  # delivery to a spawned agent
<body>
Reply with: bridle send --reply-to m-0042@dalek-home "<text>"
```

```
message m-0042 from aide@track-web:                          # bridle agent wake
<body>
Reply with: bridle send --reply-to m-0042@dalek-home "<text>"
```

```
m-0042 [note] from aide@track-web: <body>                    # bridle inbox
From: aide@track-web                                         # inbox show
m-0042 from aide@track-web to orchestrator@dalek-home: ...   # message show, message list
```

`m-0042@dalek-home` is new: a message id plus the project whose daemon numbered it. Every daemon
numbers its own messages, so a bare id typed from another checkout can name a different message.
A bare id keeps meaning "on my own daemon" (today). Wake output prints only the id and sender
today, delivery prints a reply line only for questions, and `inbox show` prints a bare id.

**A sender with no project** is shown by name alone, with no project made up:

- `human` only when the sender authenticated as the human. A reply goes to the human inbox on
  the daemon holding the message.
- Any other principal shows its own name (`aide`, `advisor/finale`), as does a message stored
  before this change.

**No reply command is printed that cannot work.** One is printed only when the daemon holding
the message can route it: it knows the sender's project, or the sender is on that daemon (an
agent there, or the human). Otherwise the line reads
`No reply address: the sender's project is unknown.`

`--json` keeps `from` as it is and adds the address in a new field.

## Replying

Built by br-rvqg.

```
bridle send --reply-to m-0042@dalek-home "..."   # (new form of the id)
bridle send --reply-to m-0042 "..."              # own daemon (today)
```

- The reply goes to the sender's name on the sender's project, taken from the stored message.
  Never to the bare role on the replying daemon, and never to a project guessed from the label.
- If that project can't be reached, the send fails and prints the command that works. If it is
  only down, the reply is queued and retried (today).
- A message with no recorded project behaves as today: it goes to the sender on this daemon, or
  is refused with the command to use when nobody there would read it (br-fjar).
- **The orchestrator's project has no aide, on purpose** (br-fjar). A reply from there to
  `aide@track-web` goes to track-web. A send to `aide@dalek-home` fails:
  `no aide listens on dalek-home; an aide is per project: aide@bridle, aide@track-web`.

## Receipts and notices

Built by br-xgrr.

Who is told what. Nobody gets a pushed "delivered" or "read" receipt; `bridle message show <id>`
answers that when asked (today).

| Notice | Goes to | From | Today / change |
|---|---|---|---|
| `send` output: `sent`, `queued`, `delivered`, `no waiter open for X` | the sender, on screen | - | print `name@project` |
| refused for good; queued 30 min | the sender, on its own project | `system@<its project>` | today; new form |
| queued 60 min | also the sender daemon's aide, "For the human" | `system@<project>` | today; new form |
| unread (one per stall) | the sender, **on the sender's project** | `system@<holding project>` | today forwarded senders only; direct senders too |
| stuck recipient | the human, once | `system@<holding project>` | today |
| ticket update, comment, mention | each watcher or mentioned agent, **on the project it listens on** | the actor's address | today only `remote:` watchers and `@project:role` |

- A daemon that knows a recipient listens on another project forwards to it; it does not store
  the mail in a local inbox. So the unread note comes from the daemon where the recipient
  actually is, and reads, for example:
  `advisor/finale@notes has not read m-0042 (5 min): it is idle, not stuck. No need to resend.`
- When the project is not known and no session of the name is listening, the note says only
  what is true:
  `no advisor/finale is listening on track-web; if it listens elsewhere, send to advisor/finale@<project>`.
  It asks for the human only when no project is known to have the session. A named session that
  has written from other projects is pointed at them.
- `aide` and the unnamed `advisor` are per project: another project's is a different session
  (br-d723). Their note names no other project and does not ask to resend:
  `no aide is listening on track-web; the mail waits in its inbox there`.
- A named advisor's notices go to `advisor/<name>`, not the shared `advisor` inbox (new).

## Unknown, ambiguous and old addresses

Built by br-yrd3.

Every refusal names the form that works. Nothing is guessed, and nothing is stored to sit unread.

```
$ bridle send advisor@nosuch "..."
no project 'nosuch'; `bridle recipients` lists projects
$ bridle send advisor/finale@track-web "..."     # no such principal there
no advisor/finale on track-web; did you mean advisor/finale@notes?
```

For `aide` and the unnamed `advisor`, which are per project, the refusal offers no stand-in:
`no aide listens on track-web; an aide is per project: aide@bridle, aide@notes`.

The suggestion appears only when the daemon knows of one. A named advisor that exists but is not
running still gets its mail held in its own inbox on the named project (hwek, today).

**Old `name@machine`** (`external:aide@vesta`), from old mail, notes and habit: accepted only
while old mail and tokens carry it, and only when it means exactly one session. It is delivered,
and the output names the `name@project` to use next time. Otherwise:

```
$ bridle send aide@vesta "..."
'vesta' is a machine, and aide on it could be: aide@notes, aide@meta-notes, aide@meta-notes-ui.
Send to one of those.
```

**br-yrd3 removes the "last project that wrote" guess** (br-3sta) for plain sends, as br-rvqg
does for replies: today a plain send to `external:aide@vesta` goes to whichever of those projects
last wrote under that label. After br-yrd3 no send picks a project that way.

If the word after `@` is both a project and a machine and the two readings differ, the same
error lists both (no such pair exists among today's names). `--reply-to` on an old message never
parses a label: it routes from the stored record.

## Mentions and visitors

Built by br-x6s4.

**Mentions in comments** are not addresses: `@advisor` means "tell this agent". An address
written without a leading `@` (`advisor/finale@notes`) mentions nobody, because an `@` right
after a letter is not a mention (today). `@advisor/finale@notes` must mention that address (new;
today it silently mentions this project's `advisor/finale`). `@notes:advisor` keeps working.
Write `\@word` for plain text.

**A visitor** is a session on a machine that does not own the project, with its own token
(`advisor@vesta` on the owner's daemon). If it waits on project P it is `advisor@P`, the same
address as a local `advisor` on P, so the two share one inbox (new: today they are two):

- **Both listening:** the local session, on the owning machine, gets the mail. The visitor gets
  it only while no local waiter is open.
- **Neither listening:** the mail waits in P's inbox for `advisor`. Whichever of the two opens a
  waiter first receives it, and it is then read; both can list it with `bridle inbox --all`.
- A session that needs its own mail uses a name (`advisor/<name>@P`).
- As built, neither the orchestrator (its mail follows its waiter) nor `human@<machine>` (read,
  not waited for; its own inbox) shares.

A visitor launched with another home project has that project's address, not P's.

## While a project moves

The address does not change. What happens to the mail:

- **Sent during the move:** the sender's outbox keeps it and retries with no expiry. Each try
  looks the project up again, so it goes to the new machine once `[projects]` points there and
  the new daemon accepts the sender's peer token (`project start` re-pairs). After 30 and 60
  minutes the notices above go out.
- **A direct send during the move** (no outbox) fails at once.
- **Already stored but unread on the old machine:** stays in the old `bridle.db`, which does not
  move. `project stop` counts and lists it first. The senders are not told.
- **Replying to a message from before the move:** the new daemon does not have the id, and says
  so. Send to the address instead.

## Does anything need a machine?

No case found, after reading the send, forward, wake and visitor code. The three places a machine
appears today, and what replaces it:

- **Visitor tokens** (`advisor@vesta`, `human@vesta`): an identity for a session on a non-owner
  machine. It is addressed by the project it listens on (see "Mentions and visitors").
- **The sender label on forwarded mail** (`agent:w1@nuc`): internal; printed from the stored
  project instead.
- **`system@<machine>`** notices: name the sending daemon's project.

Peer tokens (`peer:<machine>`) are between daemons and are not addresses.

## Worked cases

**m-6239 / m-6279 (12-22).** A comment on a track-web ticket notified `advisor/finale`, which
listens on notes. The notice sat on track-web, and the unread note told the sender to tell the
human. Under this design the watcher is recorded as `advisor/finale@notes` when it first acts on
the ticket (notes being its home project), the notice is forwarded to notes, and no note says it is not listening.

**m-1896 (12-22).** track-web's aide wrote to the orchestrator. It showed as `external:aide`, and
`--reply-to` was refused. Under this design it shows as `from aide@track-web`, and
`bridle send --reply-to m-1896@dalek-home` delivers on track-web.

**br-eupm (10-25).** Orchestrator replies went to the bare `external:aide` on `dalek-home` or
`vesta-home` and were never read. Fixed then for `--reply-to` on forwarded mail. Still open: a
send to the bare role from the orchestrator. The rule now is to use `--reply-to` or a full
address.

**br-fjar (11-14).** `--reply-to` landed at `dalek-home`'s own unread aide. Fixed then by a loud
error naming `--project <project> external:aide`, because the sender's project was not stored.
Storing it removes the cause; the error stays for old messages.

**m-20652 (12-19).** Reports meant for bridle's aide reached track-web's. `external:aide@vesta`
names several aides, and a plain send to it follows whichever project wrote last (br-3sta).
`aide@bridle` names one.

## Decisions checked against the code

| Decision | Verdict |
|---|---|
| One form `name@project`, printed without `external:` | Confirmed. Today `name@x` is read as a machine visitor (`canonical_target`), so the daemon or CLI must test for a project first. |
| Project, not machine, decides where a session listens | Confirmed: waiters and inboxes are per daemon, and the daemon is per project. |
| Exceptions keep `@machine` | Dropped (the human, br-v6zn); no case needs it. |
| `orchestrator@<host>-home` works with its waiter elsewhere | Confirmed: `forward_to_home` follows the waiter. |
| Old `name@machine` only when unambiguous | Confirmed, but new work: br-yrd3 removes today's last-project-wrote guess. |
| `--project` keeps working, same meaning | Confirmed, except with `--reply-to`, where it must match the sender (br-n8eg). |

## Rejected

- **`--project` as the only way.** Today's form, and the cause of these incidents: what is
  printed can't be typed back.
- **`name@machine` in output.** A machine hosts many projects, so it names no one session.
- **A `project:` prefix** as the address. New syntax for nothing. It survives only in comment
  mentions (`@notes:advisor`), which already use it.
- **Fixing only the outbox path** (sending all cross-project mail through it). A direct send is
  needed where there is no peer token (br-2msq), and ticket comments and watchers also need the
  caller's project.
- **`--project` in the printed reply command.** With `--reply-to` it means something else, and
  a same-numbered message on the checkout's daemon can be picked up.

## Open questions

None.
