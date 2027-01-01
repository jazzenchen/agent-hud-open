# Agent HUD MCP

Agent HUD runs an MCP server over stdio. The [TypeScript server](src/index.ts) validates requests with `@modelcontextprotocol/server`. The [engine client](../../packages/engine-client/src/index.ts) starts the Rust engine with `--app-channel` and forwards requests to the running desktop app. The app owns the session index, collection and delivery.

## Connect a client

Open **Settings → Agents** and select the client to check its MCP entry. Agent HUD checks detected, enabled clients at launch. It can add a missing entry or update the executable path of an entry it manages. Clients paused in Agent HUD and servers disabled in the client stay off.

- The managed server is named `agent-hud`. It runs `<app> --mcp --client=<id>` so a shared relay can identify the client even if it inherits another agent's environment. The [client registry](../../crates/platform/src/hud_tools/mod.rs) defines the supported clients and IDs. [Configuration paths](../../crates/platform/src/hud_tools/places.rs) account for custom profiles.
- The [customize-agent-hud skill](../../crates/platform/src/hud_tools/customize-agent-hud.md) describes how to preview an edit. Agent HUD updates copies marked `managed-by: agent-hud` and leaves a user-owned skill with the same name in place.

## Run from source

Use the [development prerequisites](https://agenthud.app/docs/en/developers/build-and-release/) and run these commands from the repository root. Keep the desktop app running for live calls.

```sh
pnpm install
pnpm run engine:build
pnpm --filter @agent-hud/mcp --silent run start
```

For a development client on macOS or Linux, use the package's executable directly to keep package manager output off protocol stdout. Replace both absolute paths.

```json
{
  "mcpServers": {
    "agent-hud": {
      "command": "/absolute/path/to/agent-hud-open/src/apps/mcp/node_modules/.bin/tsx",
      "args": ["/absolute/path/to/agent-hud-open/src/apps/mcp/src/index.ts"]
    }
  }
}
```

The engine defaults to `target/debug/agent-hud-engine` (`.exe` on Windows), resolved relative to the package. Set `AGENTHUD_ENGINE` to use another executable. Run `pnpm run test:mcp` to exercise the relay with a stand-in engine.

## HUD tools

| Task | Tools and behavior |
| --- | --- |
| Inspect the HUD | `get_hud` returns the control tree, catalog, screens and current drafts. `get_hud_screenshot` renders the app's offscreen WebView with accounts masked and session titles omitted. |
| Preview an edit | `draft_hud` proposes a change. `finish_hud_edit` releases the hold that keeps the panel open. Only the user's **Save** applies the draft. `discard_hud_draft` drops the selected screen's draft and leaves the app-wide draft in place. |
| Check usage and status | `hud_snapshot` reads the published snapshot. `wait: true` waits for an existing collection. Neither mode starts one. Use `hud_statistics` for history. |
| Check settings | `hud_capabilities` reports available features. `hud_set_preference` changes supported preferences directly. |
| Read a transcript | `read_session` takes a session `id` and an optional `limit` of 1–200. For forward paging, start at `cursor: 0` and follow `nextMessageCursor`. Pass `details: true` for usage, model calls and related sessions. |

## Sessions and messages

The app publishes [collaboration tools](https://agenthud.app/docs/en/mcp/messaging/) according to its settings. Check the recipient's **Settings → Agents** page if delivery is unavailable.

- `list_sessions` searches by `client`, `project`, `scope` and `search`. Recent uses live sessions while messaging is on. The HUD index supports `scope: "all"` and `scope: "active"`. Follow `nextOffset` until null, including on empty pages. Check `delivery.status` separately from `state` or pass `deliverable: true` to select available targets.
- `list_models` reports model choices. `start_session` opens a session with its first message. `send_message` needs `to` and `text`. `reply_message` takes `reply_to` and `text` and resolves the original sender.
- Use `get_message({ id })` for delivery, execution and replies. Only confirmed receipt sets `delivered: true`. Queued, held and kept messages remain unconfirmed. A null value means the outcome is uncertain. For pickup, use the original ID and optionally `wait` (up to 20 seconds) or `again: true` for a reread.
- `list_messages` lists the caller's own metadata for the last week. Choose `direction` of `sent`, `received` or `all`. Listing cannot consume replies. `archive_sessions` proposes a set of sessions for the user to approve.

### Reading a reply in Codex

Match the reply's `replyTo` to the original message's `id`. The originating thread owns the reply. Use `list_messages` to inspect delivery without collecting it.

When that thread reads the reply text with `get_message` (including `wait`), Agent HUD asks Codex to remove the pending push only if the thread, request ID and exact input match a single queued copy. Confirmed removal sets `reply.delivery` to `taken`. The reply stays readable in memory for up to an hour or until Agent HUD exits.

An unread or unconfirmed push can still start a new turn. A turn already under way continues. Check the reply ID before acting on it again.

### Optional TRAE CN receiver on Windows

The receiver requires the Windows TRAE CN hooks, HUD messaging tools and a matching HUD host. Check the client's rules for your account before enabling automated delivery.

1. Use `list_sessions` to identify the exact `trae-cn:` Auto session IDs and their shared trusted local project.
2. From the repository root, run `./src/tooling/pack-trae-cn.ps1 -Workspace $project -SessionId $id -Destination $output` in PowerShell. For multiple sessions pass `-SessionId @($id1, $id2)`. Choose an absolute `.vsix` path outside the checkout. The archive contains private session IDs and a local path. Keep it local.
3. Install the archive through TRAE CN's local extension installer. Select the same Auto session in the IDE window and leave it idle in the background with no editor text selected. In TRAE CN 3.4.46 the receiver stays inactive in the Agent window because its send command can target a separate chat.
4. Wait for `delivery.status: available` in `list_sessions` before relying on immediate tray delivery. Check execution with `get_message`. Removing the extension restores ordinary delivery at the next turn's completion hook.

By default, the receiver wakes only bound sessions. Add `-AllowStart` when packaging to allow one new Auto task per explicit start request in this project. An uncertain send or failed start is never retried automatically.

The extension sends a random reference valid for 30 seconds. Only a matching `UserPromptSubmit` hook can redeem it. The host checks the client, session, workspace, message ID, cancellation and expiry. For parallel sessions in one process chain, `reply_message` requires exactly one active session whose hook identifies the original delivery. Ambiguous or missing matches are refused.

### Other computers

When the host provides [device routing](../../crates/host/src/tools/devices.rs), call `list_devices` and pass the exact `device` ID to `list_sessions`. Keep that ID on subsequent session, model and message queries, including `get_message` when collecting the reply. A remote `start_session` or `send_message` also needs a unique `requestId` per task. Reuse it only when retrying that same request. Remote starts use the target client's default permissions. Omit both fields for local work.

### Transport and discovery

The [local channel](../../crates/platform/src/local_tools/mod.rs) uses `tools/mcp.sock` on Unix and a named pipe on Windows. Each request opens a fresh connection. The app can keep the channel available for messages while HUD access is disabled.

The relay requests `host_tools` at startup and every 15 seconds by default. Changes trigger `notifications/tools/list_changed`. If the app is unavailable, the engine can still list the last catalog from `tools/host-tools.json` in the app's data directory. Calls that need the app fail until it returns. Restart a client that caches its initial tool list if a new tool is missing.

The relay sends the tool name, arguments and [caller identity](src/host-tools.ts) through `host_tool`. Codex, Antigravity and OpenCode 2.1+ supply metadata. Claude Code can supply `CLAUDE_CODE_SESSION_ID`. When a shared relay has no session ID, the host can use the parent process and a plugin record to identify the session. Tool arguments cannot set the caller.

## Gemini Desktop on macOS

Use Customize → Connectors → Custom → Local MCP. Name the connector Agent HUD.
Use the absolute path of the current Agent HUD executable in quotes followed by
`--mcp --gemini-desktop`. Keep the app running with agent messaging enabled.
The connector only exposes `list_sessions`, `start_session` and `send_message`.
Gemini may restrict execution to connected folders. Full file access broadens the server's filesystem permissions.

Select `@Agent HUD` in a Gemini Task. Ask for a reply and include a distinctive phrase in your message.
The connector can pass an exact 4–96 character excerpt as `task_hint` for local verification only. When Gemini caches an older schema without this field, the first 96 characters of the outgoing text must occur verbatim in the request.
Keep the originating task visible during the tool call. The Mac checks the live
Task against local conversation records. A verified reply is submitted as a new
turn in that Task, with no polling. Ambiguous calls, changed tasks and drafts
stop delivery. The binding expires after one hour or on restart.
Check the recipient before retrying a tool error. The message may already have arrived.
