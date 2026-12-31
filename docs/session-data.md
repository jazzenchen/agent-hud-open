# Local session data

The broadcast snapshot is the HUD projection, not the history database. Its
`sessionScope: "recent"` includes sessions that are running/waiting or have
presentation activity within 24 hours. `totals`, provider session counts and
interval statistics still cover their complete canonical facts; they are not
recomputed from that smaller array.

The mounted Sessions page queries the same runtime with `sessions`:

```json
{ "scope": "recent", "offset": 0, "limit": 100, "rootsOnly": true }
```

`recent` lists seven days or sessions in flight; `active` lists 24 hours or
sessions in flight; explicit `all` includes retained indexed history. `source`
and `project` are exact filters; an omitted project means all, while `null`
selects unassigned sessions. Search matches the recorded ID, title, source,
model or project path. `parentId` selects direct children and overrides
`rootsOnly`. Sources/projects are facets of the scope and relationship filter,
before the source, project and search filters. Pages are ordered by presentation time
descending, then source, ID and path; limits default to 100 and cap at 200.

`turnBars: true` (the Sessions page) adds to each row what its card draws:
`turnCount`, `turnBars` (the newest 64 turns' new tokens by kind, the
sub-agents' part apart, the compacted turns; 15-minute periods for a log that
marks no prompts), `contextTokens` and `contextFill`. They come from the same
ledger breakdown as `session_detail` and are kept per session until one of its
logs, sub-agents' included, is read further, so a page of unchanged sessions
queries nothing again. Other lists (the HUD, MCP) leave them out.

`Session.updatedAt` is that presentation time: the latest authoritative source
event or active-child event, with the file's recorded update used only when no
authoritative event exists. Scope membership, ordering and non-running day
groups use this time. Raw checkpoint timestamps remain separate for ingestion
and duplicate resolution; this presentation rule does not change token accounting.

Copies of one log (moved to an archive folder, compressed) count once. Codex
goes on with a conversation in a new rollout when it rewinds the history after
a stopped turn: `rollout-<time>-<id>_<segment>.jsonl`, with the same
`session_meta` id and a `history_base` pointing into the rollout before it.
Every segment's calls count toward the session: its row, its page's tokens,
breakdown and calls, and Statistics, which ranks it as one session. Lists show
it once, under its newest segment; its page starts when its first segment did.
Its messages read on from one segment into the next, as one run of cursors:
Codex never writes to an earlier segment again, so a cursor taken before the
split still finds the same line after it.

A session's `client` is the client that drives it, as its log names it
("Codex Desktop", "Claude Code IDE extension"). Devin CLI and Devin Desktop's
Devin Local write one store, `~/.local/share/devin/cli/sessions.db`, which
names no client: each call there is read once, and a Devin session's `client`
and `origins` come from its latest verified origin hook ("Devin Desktop",
`desktop:devin`; "Devin CLI", `cli:iterm`, or `cli:devin` in Devin Desktop's
terminal). The ACP `usage_update` notifications the desktop app receives carry
running totals of the same calls, not one record per call, and are not read.

The response has `kind: "sessions"`, `revision`, `generatedAt`, `items`, `total`,
`nextOffset`, `sources` and `projects`. A changed revision restarts pagination
at offset zero; clients never combine pages from different revisions.
`sessionsRevision` changes for session facts, canonical selection and rolling
scope boundaries, independently of the snapshot clock. Hidden Sessions windows
stop querying and retain their last display. Partially loaded list summaries
are labelled as covering loaded sessions.

A client whose sessions are known only from its hooks (TRAE, TRAE CN, and any
completion-only client) gets rows from its hook evidence: running from its
prompt and tool-call hooks, idle at its `Stop` or two minutes after the last
renewal, titled by its first prompt, else its folder. A permission
notification newer than the running turn holds it waiting until the next
hook, for up to 30 minutes, since a turn that asked for the user reports
nothing until they answer. They carry `usageStatus: "unavailable"` and no
tokens, and leave the lists like any other session.

Claude Code registers each live process in `sessions/<pid>.json` under its
config home: its pid, when it started (`procStart`), the session it runs, the
version that wrote the file, and what it does now (`status`: `waiting` for the
user, `busy`, `idle`). Every Claude Code process of a registering version
writes one, a headless `-p` run too, and `/clear` and `--resume` rename its
session in place. It removes the file as it exits cleanly; a process killed
outright, as a closed terminal tab kills it, leaves the file behind. Every
collection pass reads the registry (a file again only when it changed) and
asks each pid whether it still runs, the process that started when the file
says (on macOS; signal 0 elsewhere on Unix; on Windows every registered
process still counts as running). The platform layer answers that question
(`Pids`); the registry itself holds no OS code.

What a Claude session's process says comes before the transcript's clock:
- A running process that says the session waits holds it waiting for as long
  as it says so, past 30 minutes; one that says it is busy holds it running
  unless something says it waits.
- A session no running process claims has ended: it is idle, with no requests
  and no attention, when its process left after its last event, or, for a
  root session of the terminal, the desktop app or a headless run written by
  a version the registry shows registering, when its transcript says it runs
  or waits and no running process names it (after a relaunch of Agent HUD,
  say). Sub-agents, other clients and older versions keep the transcript's
  30 minutes.

`session_detail {id}` loads only the requested parser checkpoint and returns
its session, recorded usage entries, parent and children, including relationships
outside the HUD projection. With the usage ledger it also returns `sessionUsage`,
the same breakdown as agent-hud-native-open's `SessionUsage` for a host to publish:
every model and each model's 15-minute periods by agent id, the sub-agents' part
and the kept turns, with times in milliseconds and money as exact decimal
strings. For a requested `turn`, `turnCalls` lists that turn's calls
(each with the `log` it was recorded in) and `agents`: the sub-agents with calls
in it, each with its log, name and type (Claude Code's `agent-*.meta.json`
beside the log, else the log's title), the log that started it, when it began
and was last heard from, and whether it still runs. The session page draws them
as the turn's sub-agent timeline. Existing content stays visible while that session's
facts refresh; unrelated snapshots do not re-read a cold detail. These queries
use committed local facts and do not start collection or provider requests.
Local MCP exposes indexed discovery through `list_sessions`. `read_session` returns a compact recent page by default and includes full details on request. Synthetic
responses are available only after explicit `--demo`; failures never activate
sample data.

## Whether a reply was seen

A snapshot session's `replySeen` says whether the person has opened the
session in its own app since its latest reply: `true` or `false`. It is there
only once the latest turn has ended and only where that app keeps a record of
it; a session without it is unknown. The answer is worked out against the
session's own `liveFacts` as they are in the same row, so the HUD lets go of
the reminder it keeps for a turn only when `replySeen` is `true` and
`liveFacts.turnId` is still that turn.

| App | Where it is read | Seen when |
| --- | --- | --- |
| Codex | `thread_read_receipts` in `state_5.sqlite` under the Codex home (since Codex's migration 61): the thread's `first_unread_turn` and `last_published_turn` | The receipt has caught up with the session's latest turn (`last_published_turn` is that turn or a later one), and `first_unread_turn` is empty, as opening the thread leaves it, or a later turn. `''` (marked unread from the start), that turn or an earlier one is not seen. No receipt, an older Codex without the table, or a receipt that has not caught up yet: unknown. Turn ids are UUIDv7, the same as the rollout's `turn_id`, so they compare by time. A `codex exec` thread is almost always unread. |
| Antigravity's app | `last_user_view_time` in the conversation's annotation, `annotations/<id>.pbtxt` beside `conversations/` | That time is at or after `liveFacts.endedAt`. The command line's annotations, and those of the sessions Agent HUD starts through it, hold a title alone: unknown. |
| The Claude desktop app | `lastFocusedAt`, in milliseconds, in the session's tab: `claude-code-sessions/<org>/<account>/local_<id>.json` | The tab came to the front at or after `liveFacts.endedAt`. A session open in two tabs, or in none, is unknown. The app moves that time only as a tab comes to the front, so a reply watched as it came in, and then left, reads as not seen. |

The cheap look between passes and each pass stat these files for the sessions
the last snapshot listed, and read again only those that changed: Codex's
database read-only, by those threads' ids alone. An answer that changes brings
a snapshot on, and a changes-only request carries it; no list changes with it,
so the usage projection stays as it is.

## The session directory

Core's `directory` says of every session where it stands, the session it comes
from, who has it open and what may be done with it. It joins the agents' own
answers ([Sessions](agent-contract.md#sessions)) with what is put away in Agent
HUD, once per usage projection.

| State | What it is | Where it shows |
| --- | --- | --- |
| `listed` | Its agent lists it, and it is not put away here | Every list |
| `archived` | Archived by its agent, or in Agent HUD alone | The Archived view |
| `deleted` | Its agent has it no more; its tokens still count | Nowhere |
| `unlisted` | Its agent's own list leaves it out while its log is there: one its agent never lists, such as a `codex exec` run, or one that may have been deleted | Recent sessions, history and search |

The lists of the last days (the HUD, the Mac's Sessions page, what phones read)
keep their scopes; the directory has no time limit. A sub-agent is no entry of
its own: it is listed where its parent is, whatever its own age.

- `session_directory {before?, search?, offset, limit}` lists the main sessions
  in few words each, the latest first: `source`, `id`, `title`, `at`, `cwd`
  (where its agent works now), `folder` (the one a list puts it under: where it
  was started, a worktree's being its repository's; `sessions` has it too),
  `client`, `surface`, `startedBy` and `startedBySource` or `sideChatOf`, how
  many `children`, `text: "gone"` where the agent cleared its log. `before`
  leaves out those active since, which the reader has from the lists of the last
  days. `unlisted` names the sessions in those lists omitted by the agent:
  the ones active since `held`, how far back the reader's go (`before`, unless
  given). `search` finds them too, of any age (`state: "unlisted"`).
- `session_entry {source, id}` gives one session of any age and any state: its
  row as `sessions` has it, `state`, `archivedAt`, `text`, `holder` (`nobody`;
  `open` and by which surface; `ask`, where only a lock says; `cannotTell`),
  `can` (`archive`: by its `agent` too, or `here` alone; `restore`; `take`),
  `takes` (what its agent does besides as it archives it: the `worktree` it
  deletes, the `sessions` it archives along), `asked` (how its driver is asked
  about it), `inClient` and `said` of an archived one, and its direct
  `children`. Null for one nobody knows.
- `session_transcript {source, id, before?}` gives what was said, read from the
  agent's log now and kept nowhere: about 2 MB of it at a time, the latest
  first, each stretch from where a turn starts, as `conversation_feed` facts
  with the words alone; `before` is the cursor of the stretch before it. `text`
  is `gone` where the log was taken away, and `unread` for an agent whose
  conversations are not read.

## Where some clients' tokens come from

A session's tokens come from one source for each call; when a client reports
a call in more than one place, the best one counts it and the others give way.

| Client | Sessions and live state | Tokens |
| --- | --- | --- |
| Qoder, Qoder CN, QoderWork | Claude Code's lines in `projects/<folder>/<session>.jsonl` under `~/.qoder` (`QODER_CONFIG_DIR`), `~/.qoder-cn` (`QODERCN_CONFIG_DIR`), `~/.qoderwork` and the older Qoder IDE's `SharedClientCache/cli/projects`; the Qoder desktop app (0.5) runs qodercli's own runtime and writes to `~/.qoder` like the CLI. Sub-agents in `<session>/subagents/`. A session's id is the one its hooks report; it is titled by what the person first typed (`humanInput.text`), and a message another session sent (`origin.kind: "peer"`) is a prompt of its own. A session with no transcript there is read from Qoder's runtime event log, `logs/sessions/<project>/<session>/segments/*.jsonl` under `~/.qoder`: its turns, models and prompt previews, but no reply text; a transcript, where there is one, wins. Each build is a client of its own. | Each response's usage; Qoder's `input_tokens` holds its cache reads, which count apart. Qoder CLI 1.1.85 writes tokens only for a model of the user's own key or with `QODER_EXPOSE_TOKEN_USAGE` set, and otherwise records `usage.credits`: such a response has no tokens, and its model is the one the reply names (`auto`). The runtime log's `turn.finished` counts are read the same way, and are 0 under the same rule. Qoder CN's older `QoderCN/SharedClientCache/cache/db/local.db` adds its assistant messages. |
| Alma | `chat_threads.db` in Alma's application data folder (`chat_threads`, with the folder its `workspaces` row names). | `usage_records`, one row per model call; its `input_tokens` holds the cache's reads and writes, its `output_tokens` the reasoning. |
| Copilot CLI | `session-state/<session>/events.jsonl` under `~/.copilot` (`COPILOT_HOME`). | `session-store.db`'s `assistant_usage_events`, one row per call (its input holds the cache's reads and writes, its output the reasoning); else the OTel export's chat spans; else the `session.shutdown` totals, each counted by what it adds. The first store row of a session replaces what the others counted. The Copilot desktop app's `data.db` is not read: its sessions keep `session-state` too. |

## Forks read with their parents' readers

Kilo Code, MiMo Code and TeleAgent keep OpenCode's database, and Oh My Pi
keeps Pi's logs, each under folders of its own. Each is its own source, with
its own session ids (`kilo:`, `mimocode:`, `teleagent:`, `omp:`), read by its
parent's reader:

| Client | Sessions | Left out |
| --- | --- | --- |
| Kilo Code | `$XDG_DATA_HOME/kilo/kilo.db` | Tasks moved in from the VS Code extension (`ses_migrated_*`, no tokens); the JSON files it copied into the database; rows whose data is not JSON |
| MiMo Code | `$XDG_DATA_HOME/mimocode/mimocode.db` | Messages imported from Claude Code, Codex or OpenCode (`external_import`), which are read where they were made; the made-up title "Untitled" |
| TeleAgent | `$XDG_DATA_HOME/TeleAgent/users/<account>/teleagent.db`, one per signed-in account | Nothing of its own; it loads no OpenCode plugin, so its sessions show tokens without live state |
| Oh My Pi | `~/.omp/agent/sessions` | Entries a moved or forked session copied from the one it continues (older than its header); the copies `omp gc --compress` stages in `.omp-gc-compress-*`; calls outside the conversation (`model_usage`) count, without changing the session's model |

Not read: Kilo Code's and MiMo Code's release-channel databases
(`kilo-<channel>.db`, `mimocode-<channel>.db`), `KILO_DB`, `MIMOCODE_DB` and
`MIMOCODE_HOME`; Oh My Pi's profiles, its XDG folders and a
`PI_CODING_AGENT_DIR` it shares with Pi, which Pi reads.

## Sessions kept as a running total

Factory Droid keeps each session in `~/.factory/sessions/<folder>/<id>.jsonl`
beside `<id>.settings.json`. The transcript holds no tokens; the settings file
holds the session's own (`tokenUsage`: input, output, cache reads and writes,
thinking as reasoning; a Task sub-agent's are in its own session, which names
its parent by `callingSessionId`), a running total Droid rewrites in place after
each call. The engine reads the settings file whole each time it changes, as one
call keyed by the session and dated by the file's modification time, so a
reading replaces the last one rather than adding to it: a session's tokens all
fall at its latest change, and none is estimated per reply. The model is the
router's pick (`effectiveFactoryRouterModel`) for `auto`, and a custom model by
its display name without Droid's `[Provider]` label and index. The title,
folder and parent come from the transcript's first line (`session_start`),
which Droid rewrites when the title changes; the transcript is part of the
settings file's stamp, and its last write is the session's activity time.
`archivedAt` archives a session, and says when.

## Whole-file and database sources

Most clients append to their logs, which are read from where the last read
stopped. A few write their sessions differently:

- **Cline** keeps each session in `~/.cline/data/sessions/<id>/` since 4.0
  (its VS Code extension and its CLI alike): `<id>.messages.json`, written
  again whole, with each call's `metrics`, and a sub-agent's
  `<agent>.messages.json` beside it, listed under the session. The manifest
  `<id>.json` gives the title, folder and model. Older tasks
  (`tasks/<id>/ui_messages.json` in each VS Code-family editor's
  `globalStorage/saoudrizwan.claude-dev`, and in `~/.cline/data` for JetBrains
  and the first CLI) are read too; a task found under several editors counts
  once, as one session.
- **Roo Code** keeps the same task files in
  `globalStorage/rooveterinaryinc.roo-cline`, with `history_item.json` for the
  title, folder and parent task. Its `tokensIn` counts the cache since v3.29.5,
  Cline's does not (except through its "OpenAI Compatible" provider); both are
  recorded as fresh input apart from cache reads and writes.
- **Goose** keeps one SQLite database, `sessions/sessions.db` in its data folder
  (`~/.local/share/goose`, `%APPDATA%\Block\goose\data` on Windows,
  `GOOSE_PATH_ROOT/data`). Each call is a row of `usage_ledger` (Goose 1.42 and
  later); a pass reads the rows after the last one read, then the sessions
  changed since, for their names, folders, sub-agents' parents and archive
  state. A row carried forward from before the ledger is left out, since its
  time is not its calls'. Older databases give each session's running totals.

None of these layouts has been checked on a machine with the client
installed yet; the samples in `src/crates/agents/tests/fixtures/` are made up
from each client's source.

## Archived sessions

An agent's own archive is the truth: what it archived leaves every list, count and phone record here with its
sub-agents, what it restores is listed again, and Agent HUD keeps nothing of it. Its usage still counts. Where each agent
tells it is in its descriptor ([Sessions](agent-contract.md#sessions)).

`archived-sessions.json` beside `settings.json` keeps only what no agent does (core's `archive`): the sessions the person
archived in Agent HUD, from the Statistics window, a product's page or an agent's card (`docs/agent-messages.md`,
Archiving), whose agent has no way to archive them (`no`), would not (`refused`), or is still to do it (`waiting`,
`inUse`, `notRunning`), with that agent's reason (`said`). It is no part of the ledger, which can be built again. Such a
session leaves the lists at once. Once its agent archived it the row is dropped; the agent's answer stands in memory
until its own list or the session's log says the same, for at most five minutes.

- **Archiving** goes through the host's one entry (`session_actions`) to the agent's driver
  ([Acting on a session](agent-contract.md#acting-on-a-session)), with the application's lock let go. Only a person
  starts one, by a click or by confirming an agent's card. An agent that cannot do it now is asked again after a minute,
  and after two and then four where it has the session in use.
- **The person chooses**, every time: a click on Archive opens the two ways, the session's client too, or Agent HUD alone
  (`hereOnly`), and archives nothing by itself. On an agent's card they choose once for the whole batch. Each way says
  what it does: who archives the session and where it is then found, what that waits for, what goes with it; and of the
  second, what stays as it is. Where its client cannot, that way stays in sight, not to be chosen, and says why. A
  session archived here alone is never passed on (`no`), and what Agent HUD runs of it is handed back all the same.
  The ways in:

  | Agent | Through |
  | --- | --- |
  | Codex | A short-lived app-server, one for all the threads: `thread/archive`, `thread/unarchive` |
  | DeepSeek Harness | Agent HUD's plugin: `archives/<host>/<id>.json`, Harness's own `workspaceRegistry`, channel 7 |
  | Kimi Code | Its KAP server: `:archive`, `:restore`. Where no Kimi Code runs, one started for it (2.7 and later) |
  | Claude desktop app | Agent HUD's plugin in another session open there (`docs/agent-messages.md`, Claude Code). Only for the sessions the app lists |
  | Antigravity | Its app's language server, while the app runs: `ConversationService/UpdateConversation`, after `GetConversation`. Only for the app's own conversations |
  | Qwen Code (0.20 and later) | A `qwen serve` started for it in the session's folder: `POST /sessions/archive`, `/sessions/unarchive` |

  Every other agent, Claude Code's command line among them, has no way in, and a code says why
  ([the way in](agent-contract.md#acting-on-a-session)). No agent's own files are written.
- **Qwen Code.** Its daemon archives a session a terminal has open, whose next message then begins a second log of it
  that Qwen can neither archive nor restore (tried, 0.24.3 and 0.28.6). So one a running Qwen has open waits, by the
  files it writes for others (`agents::qwen::running`). The daemon is started in the session's folder, as Qwen keeps
  its sessions by it: where that is gone there is no way in.
- **Antigravity.** The conversation is looked at first; one whose turn runs waits. The write goes once, to the address
  that has the conversation, and an answer that is lost is settled by looking again. It does not follow the switch for
  messages through the language server, and it was played by a stand-in only: it is to be tried in the app.
- **What the list shows meanwhile** (`packages/ui/src/lib/leaving.ts`, with its look in `global.css`; Web Remote has the
  same file). The title is struck through at the click and the line breathes while the entry has not answered. Archived,
  the row is wiped and its height closes; one its agent is still to take, or would not, says why for a second first; one
  that failed stands again as it was. No timer stands in for an answer: the times there only let a step already begun be
  seen to its end. A row keeps its place and its step whatever list is read meanwhile, and one that left does not come
  back with a list read before. A restored session is wiped from the archive and written into the list.
- **What the Claude app does besides.** It stops the session's process, deletes a worktree made for the session unless
  something uncommitted is in it, and archives the side sessions that have finished or share that worktree. The menu and
  the card say so before the click, where there is something to say (`takes`): a worktree the app has on record, in the
  session's own file (`worktreePath`, `folderWorktrees`) or in its list of those it made (`git-worktrees.json`,
  `leasedBy`), and not one made with git by hand or by an agent; and side sessions that would go along. It turns
  down a session that works, is pinned or on screen, has a command running in its terminal, or may hold unsaved changes.
- **Restoring** asks the agent that archived the session, and drops the row of any other. Nothing is kept of a restore
  that failed: the session stays archived, and the answer says why. One whose agent has no way in offers no restoring
  here.
- **Coming back by itself** (`archive/news.rs`) is for the rows kept here alone: on a prompt or a turn that began since,
  a question or approval asked since, or any message since where nothing ran when it was archived. One archived mid-turn
  comes back when that turn ends; the words on the way there bring nothing back. The session whose agent asked for the
  archiving is not brought back by the end of that turn. For the rest its agent decides.
- **A message into an archived session** restores it first, then goes in. No agent does that itself (2026-12-13): Codex
  0.172 refuses the message, Kimi Code 2.8 runs it and keeps the session archived, Harness 0.2.1 takes it and drops it.
  Nothing is restored where the message could not go in all the same, as into a Claude Code session nothing runs, and an
  agent's message restores nothing in the Claude app.
- **The list** (`archived_sessions`, with `limit`, `search` and `sources`) is both kinds together, main sessions that
  still have a log, the latest archived first. The time is Agent HUD's own, or the agent's where it keeps one; for Codex
  its database's. One whose agent does not say stands where its last message puts it, with no time. Each row says where it
  is archived (`inClient`, `archiver`) and whether it can be restored from here (`restores`). The snapshot says how many
  there are and a number that changes with them (`archived`); no phone record lists them.
- **What is said beforehand** is the driver's own answer (`Along`), so no window keeps a list of its own: `yes`,
  `whenRunning`, `whenFree` (that client has this session in use), `needsPlugin` or `no`. `waitsFor` beside it says for
  what, where known: another `session` open in that client (the Claude app), or the program that has this one open
  (`codexApp`, `codexCli`). `wayIn` names the way the agent is asked and `cannot` why it is not, both as codes of the
  driver's, so two clients of one agent may differ; `clientName` is the session's own client and `reopens` the command that
  opens it there again. The words are in one table per surface: `packages/hud/src/archive-ways.ts` for the Mac's windows
  and the card, `session_actions/ways.rs` for a phone's answers, `archive-text.ts` for Web Remote. A code that has no
  words yet gets a general line, never none. A client joins those asked only
  once archiving was tried in it on a real session.
