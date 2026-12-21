# Subscribe to Agent HUD events

This preview supports read-only notifications from the desktop app. A handler can run a local executable or send an HTTP POST. Each receives the same flat UTF-8 JSON object. No listener or polling loop is needed in a command plugin.

## Try a local command

Copy [turn-log](../src/packages/app/examples/turn-log) to `~/.agent-hud/plugins/turn-log/`. The sample needs Python 3 and an executable `record.py` on macOS or Linux.

1. Open **Settings → Experimental → Custom plugins** and click **Refresh**. Copying a plugin alone leaves it disabled.
2. Review its commands and webhook destinations. Click **Choose events**, select the events to share and click **Enable**. Wildcards expand to supported event names. Only the selected names are saved.
3. Run a turn in a connected agent and check `turns.log` in the plugin folder. To edit the selection, choose events again and click **Save**.

Only enable code you trust. Commands run with your account privileges. The content switch controls which fields Agent HUD sends. It does not sandbox a command. Webhooks can send data off the computer. Settings displays the origin of each webhook and omits credentials, paths and query strings.

A plugin requesting `content` needs explicit consent before it can run. Use **Disable and revoke** to remove its entire grant. Changes made in Settings take effect immediately. Queued deliveries for the previous selection are discarded. A command or HTTP request already in progress may finish.

### Manual configuration

Settings and the desktop app use `~/.agent-hud/enabled-plugins.json`. This entry subscribes to one event declared by the sample plugin.

```json
{
  "turn-log": {
    "permissions": [],
    "events": ["session.turn.completed"]
  }
}
```

The shorter entry `"turn-log": []` subscribes to every event matched by its manifest, including future matches. Preserve other entries when editing by hand. Restart Agent HUD to load manual file changes.

The folder name must match the manifest's `name` and use ASCII letters, digits, underscores or hyphens. The manifest is [plugin.json](../src/packages/app/examples/turn-log/plugin.json). Use an exact event type or one trailing wildcard. Every matching handler runs, so avoid overlapping patterns for the same destination.

For each notification Agent HUD starts the executable directly in the plugin directory. Use a relative path to an executable inside that directory. No shell expression is evaluated. Read one JSON document from stdin through EOF and exit with code zero for success. Stdout and stderr are ignored. A handler cannot approve a request or change a message.

## Send a webhook

Use a handler like this in the same manifest's hook list.

```json
{ "type": "http", "url": "http://127.0.0.1:5678/webhook/agent-hud", "timeout": 5 }
```

The body is JSON with content type `application/json`. Only loopback addresses and localhost may use plain HTTP. Other destinations require HTTPS. Redirects are disabled. A 2xx response signals success.

## Payload and delivery

```json
{
  "type": "session.turn.completed",
  "version": 1,
  "event_id": "evt_35c0d435b6630560",
  "time": "2026-12-18T02:40:00.123Z",
  "agent": { "id": "codex", "name": "Codex", "client": "Codex CLI" },
  "session_id": "codex:abc",
  "native_session_id": "abc",
  "turn_id": "t1",
  "usage": { "model": "example", "input_tokens": 10, "output_tokens": 20 }
}
```

Fields depend on the source. Ignore unknown fields and types. Deduplicate with `event_id`. The desktop app writes the available event names and static agent integration capabilities to `~/.agent-hud/capabilities.json`. A capability describes integration support. The active client and session determine which facts actually arrive.

- `session.created` and `session.ended` report a known creation time and detected process closure.
- `session.turn.started` and one of `completed`, `failed`, `interrupted`, or `limited` under the same prefix describe observed turn changes. Token counts come from metered calls within the turn's time window when available.
- `session.waiting` reports a client notification with no request card. `session.context.compacted` reports a confirmed transcript boundary.
- `quota.low` and `quota.reset` follow quota alerts.

By default payloads include metadata such as the working directory and session IDs. To receive available titles, prompts, messages and errors, request `"permissions": ["content"]` in the manifest and approve **Allow content access** in Settings. Missing grants and unknown permission requests disable the plugin.

Transcript events follow collection and can arrive after the underlying action. They cover visible top-level sessions. There is no historical replay on launch. Each plugin processes its own queue in order. The default handler timeout is five seconds, bounded to 1–60 seconds. Delivery is best effort. A full queue (256 events) drops new events. Failures are never retried.

## Observe message delivery

Subscribe to `session.message.*` to follow attempts made by the running desktop app, including the initial prompt of a new session. Each event includes `from`, `message_id` and `request_id`. Group attempts by message, and match an outcome to its sending event by request. A fallback can fail on one attempt and succeed on another. When the caller has no separate message ID, the request ID serves both purposes.

- `session.message.sending` follows creation of the attempt record, before the client is asked. Only plugins with content access receive `text`. The session ID may still be unknown. Delivery proceeds without waiting for the plugin.
- `session.message.delivered` reports confirmed start or steering. It can include `turn_id`. The turn itself can still fail later.
- `session.message.failed` reports a definite failure, including refusal, expiry or confirmed cancellation. Use `code` for the reason.

Outcomes include `channel` only when the execution receipt supplies it. Waiting, queueing, pickup and uncertain acceptance do not confirm an outcome. A sending event can remain unmatched. Preflight errors before journaling, interrupt operations and replays of stored receipts produce no message events. Pending correlations live in memory for the current desktop run, with a seven-day window.

## Observe approval requests

Add a subscription like this to a plugin manifest. The executable receives one event on stdin. Its output has no effect on the request.

```json
{
  "name": "approval-log",
  "hooks": {
    "session.request.*": [{ "type": "command", "command": "./record" }]
  }
}
```

Match `session.request.opened` and `session.request.closed` by `request_id`. Each reports the request `kind` (permission, question or plan), plus the session, turn and `tool` when available. The events follow the desktop request queue directly, so a quick answer between snapshots still produces both events. Refreshing a card or removing an already answered card produces no extra events. Automatic approvals bypass the queue and produce neither event.

Only the opening event can include a `request` object. It requires the content grant and may contain command input, file changes, questions or a plan. Closing events never include reply text or selected answers.

| Closing `reason` | Meaning |
| --- | --- |
| `answered` | The waiting adapter received a validated decision. `answered_by` identifies the HUD or phone path (`hud` or `phone`). `decision` gives the action, such as `allow`, `deny`, `leave`, `answer` or `approve_plan`. |
| `timeout` | The wait expired. `answered_by` is `timeout`. |
| `settled` | The source adapter stopped asking. The desktop may have no record of the user's choice. |
| `cancelled`, `disconnected`, `cleared` | The request was withdrawn, the waiting receiver was gone when answering, or the queue was cleared. |

Only an answered request reports a decision. Closing a request says nothing about whether the underlying tool ran.

## Observe session actions

Subscribe to these exact names to follow actions taken by Agent HUD. Each notification carries the standard envelope, including `agent`, `session_id` and `native_session_id`. Granting content access adds no fields to these events.

| Event | When it fires |
| --- | --- |
| `session.taken_over` | A driver confirms a new takeover, whether requested directly or needed to deliver a person's message. |
| `session.returned` | Agent HUD releases a Codex takeover or stops a Claude Code background job, including a handback during archiving. |
| `session.archived` | Agent HUD saves a new archive entry. Each session in a batch gets its own event, including HUD-only archives. |

Archiving can happen before a driver releases the session or the client finishes syncing. Client retries and acknowledgements do not produce a second archive event. Restoring and archiving again produces a new event with its own `event_id`.

Failed actions, redundant requests and reading an existing state produce no events. Changes made independently in another client and restoring a session are outside these three subscriptions.

## Report events from a custom agent

### Automatic setup for Claude Code compatible agents

In **Settings → Experimental → Custom agents**, enter a display name. Select the agent’s executable and its own configuration directory. On macOS the file chooser shows hidden folders. You can also enter absolute paths. Choose **Install hooks** to register the agent and update `settings.json` in that directory. Restart the agent and review the hooks if prompted. The first session or prompt should appear in the HUD while its listener is running.

Use an agent that supports [Claude Code command hooks](https://code.claude.com/docs/en/hooks) and a separate settings file. The installer adds SessionStart, UserPromptSubmit, Notification (idle_prompt), PostCompact, Stop, StopFailure, SessionEnd and PermissionRequest handlers. Permission decisions return in the Claude format. Use **Remove** to unregister and remove the matching handlers. Other handlers stay in place.

The selected executable must appear in the caller’s process ancestry, either directly or as the interpreter’s script. A launcher that exits before the agent runs may not be detected. Select the actual agent program. This check helps attribution, not authentication. The integration only receives live callbacks and answers requests. It does not start the agent, send chat messages or import past transcripts.

### Advanced manual setup

Open **Settings → Experimental → Custom agents → Advanced · Manual setup**. Register `custom-demo` with a display name. Use a unique ID with up to 56 lowercase ASCII letters, digits and single hyphens after `custom-`. Registration accepts reports from local processes using this ID. It does not authenticate the calling program. Removing the entry stops new reports. Plugin subscriptions and content grants remain separate.

With the desktop hook listener running, invoke the desktop executable once per event. Replace `agent-hud` with its full path if needed. Write one UTF-8 JSON object to stdin and close it. Keep each local IPC frame under 1 MiB including the envelope. Send events in order.

```sh
echo '{"type":"session.created","session_id":"s1","cwd":"/work","title":"Run checks"}' | agent-hud hook custom-demo
echo '{"type":"session.turn.started","session_id":"s1","turn_id":"t1","prompt":"Run tests"}' | agent-hud hook custom-demo
echo '{"type":"session.turn.completed","session_id":"s1","turn_id":"t1","message":"Passed","usage":{"input_tokens":42}}' | agent-hud hook custom-demo
```

Supply the native `session_id` (nonempty, up to 256 bytes, no control characters). HUD assigns the time, event ID and registered identity. Subscribers see `custom-demo:s1` as the session ID and `s1` as the native ID. Use a distinct `turn_id` per turn. Optional fields include `cwd`, `title`, `prompt`, `message` and `usage` (model and token counts). Usage does not update billing.

Other supported reports are `session.waiting` (message), `session.context.compacted` (trigger `manual` or `auto`), `session.turn.failed` (error), `session.turn.interrupted`, `session.turn.limited` (limited_until) and `session.ended` (reason). Ordinary reports have no stdout. Delivery is live and best effort, with no offline replay. Invalid reports, unknown agents, child sessions and HUD-owned events such as message delivery, request closure and archiving are ignored. A zero exit status does not confirm delivery.

### Wait for a decision

```sh
echo '{"type":"session.request.opened","session_id":"s1","request_id":"r1","kind":"permission","tool":"shell","request":{"title":"Run tests?","input":"cargo test"}}' | agent-hud hook custom-demo
```

Supply a unique `request_id` within the session (same constraints as `session_id`) and a nonempty `request.title`. The command waits for the normal HUD request queue. A reply such as `{"request_id":"r1","decision":"deny"}` uses your original ID. Subscribers see the HUD queue ID for both open and close. Plugins cannot answer.

- `permission` returns `allow` or `deny`, optionally with a message.
- `question` requires `request.questions` such as `[{"answer_key":"target","question":"Where?","options":[{"label":"Local"}],"multi_select":false}]`. An `answer` carries `answers` keyed by answer key, with selected labels and optional custom text.
- `plan` requires text in `request.plan`. Expect `approve_plan` with optional `accept_edits`, or `keep_planning` with an optional message.

An unavailable listener, timeout, dismissal or invalid request can leave stdout empty. **Never treat silence or exit status as approval.** Check the returned request ID and decision before acting.
