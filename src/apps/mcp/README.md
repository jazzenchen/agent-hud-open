# Agent HUD MCP

The service uses the current official TypeScript MCP SDK v2 (`@modelcontextprotocol/server`) and attaches to the running native application through `@agent-hud/engine-client` and the Rust engine’s `--app-channel` relay. The SDK owns the MCP transport, protocol compatibility and input validation. No transcript parsing is duplicated in TypeScript.

Build the Rust engine from the monorepo root first:

```sh
npm run engine:build
npm --silent run mcp
```

Use a direct executable in a client configuration so npm's status messages do not enter protocol stdout:

```json
{
  "mcpServers": {
    "agent-hud": {
      "command": "/absolute/path/to/agent-hud-open/node_modules/.bin/tsx",
      "args": ["/absolute/path/to/agent-hud-open/src/apps/mcp/src/index.ts"]
    }
  }
}
```

The default engine path is resolved relative to the package, not the client's working directory. Set `AGENTHUD_ENGINE` to select a packaged executable.

The app adds this server to the agents it supports when it starts; each agent's page in Settings → Agents shows whether it is in place. On supported Unix hosts the app owns a user-private local socket, with no network listener. An absent/disabled app returns an error; the relay never opens the database or starts collection. Windows named-pipe support remains unavailable.

Tools: `hud_snapshot`, `hud_statistics`, `hud_capabilities`, `hud_set_preference`. `hud_snapshot({ wait: true })` waits for a collection in progress. Neither snapshot mode starts collection. Statistics/session reads use the existing Runtime. Read tools do not install hooks, submit prompts or answer approvals. Write tools change only appearance/animation preferences and declare that they are not read-only. Unsupported product features remain unavailable and are listed by `hud_capabilities`.

The nine collaboration tools share session and message IDs.

- `list_sessions` searches by `client`, `project`, `scope` and `search`. Recent uses live sessions while messaging is on. The HUD index supports `scope: "all"` and `scope: "active"`. Follow `nextOffset` until null, including on empty pages. Check `delivery.status` separately from `state` or pass `deliverable: true` to select available targets.
- `read_session({ id, limit: 10 })` reads the latest ten messages. For forward paging, start at `cursor: 0` and pass each `nextMessageCursor` as `cursor`. Request `details: true` for usage, model calls and related sessions. The end of the log alone cannot establish completion.
- `list_models` reports model choices. `start_session` opens a session with its first message. `send_message` needs `to` and `text`. `reply_message` takes `reply_to` and `text` and resolves the original sender.
- Use `get_message({ id })` for delivery, execution and replies. Only confirmed receipt sets `delivered: true`. Queued, held and kept messages remain unconfirmed. A null value means the outcome is uncertain. For pickup, use the original ID and optionally `wait` (up to 20 seconds) or `again: true` for a reread.
- `list_messages` lists the caller's own metadata for the last week. Choose `direction` of `sent`, `received` or `all`. Listing cannot consume replies. `archive_sessions` proposes a set of sessions for the user to approve.

Every agent that can take messages does by default; one whose vendor's terms limit this, or do not say, has a "Let other agents message …" switch on its page in Settings → Agents. The relay asks the app for that group's tools (`host_tools` over the same socket) at start and again every 15 seconds, and lists them while the group is on. It adds and removes them as the group is switched, and tells the client with `notifications/tools/list_changed`. Antigravity and DeepSeek Harness run one relay for all their sessions, so the group switched on later, or an app that was not running yet when the relay started, still reaches them. Each question opens its own connection to the app, so an app that quit and came back (an update, a reopen) is reached by the next one. While the app cannot be asked, the engine answers with the tools the app last listed, which the app keeps beside its socket (`tools/host-tools.json` in its data folder) whenever they change. So a running relay keeps its list, and a relay a client starts while the app is away lists them too: an update stops every relay, and Codex starts a new one at once but reads a relay's tools only when it starts it (its handling of `tools/list_changed` is off by default), so one that listed none would keep the session without them until Codex restarts. A call goes to the app as `host_tool` with its name, its arguments as given and `caller`, the agent session that called as its client names it: Codex puts the thread and turn in each call's `_meta` (`threadId`, `x-codex-turn-metadata.turn_id`), Antigravity its conversation (`antigravity.google/conversation_id`), OpenCode 2 its session from 2.1 on (`ai.opencode/sessionID`), and Claude Code starts the relay with `CLAUDE_CODE_SESSION_ID` in its environment. DeepSeek Harness names none and runs one relay per host for all its sessions, so for a call no client names the relay adds `parent`, the process that started it; the app finds the session from the note Agent HUD's Harness plugin in that host leaves while the call runs, and `parent` never reaches the tools. No argument the agent writes takes its place. While agent messages are on, the app keeps the socket open even with HUD tools off; HUD tools still answer only while their switch is on. `pnpm run test:mcp` runs the relay against a stand-in engine.

At launch, Agent HUD checks the configuration of each detected, enabled client. It adds a missing MCP entry and updates its own entry if the executable moved. Clients paused in Settings → Hooks & Plugins and servers explicitly disabled in the client stay off. The check does not require a running MCP process. Agent HUD installs two components.

- **The server, as `agent-hud`, running `<app> --mcp`:**
  - Claude Code: `claude mcp add --scope user`.
  - Codex: `codex mcp add`.
  - Cursor: an entry under `mcpServers` in `~/.cursor/mcp.json`, which its editor and command line share.
  - DeepSeek Harness: a marked block in `$DSH_HOME/cordis.patch.yml`, the patch every profile reads.
  - Antigravity: an entry under `mcpServers` in `~/.gemini/config/mcp_config.json`, which its app and `agy` share. The desktop app ships without `agy`, so the file is edited directly.
- **The `customize-agent-hud` skill** (`src/crates/platform/src/hud_tools/customize-agent-hud.md`). It teaches the agent the draft, look and finish steps.
  - Each client gets it in a folder of its own: `$CLAUDE_CONFIG_DIR/skills` (else `~/.claude/skills`), `~/.agents/skills` for Codex, `~/.cursor/skills`, `$DSH_HOME/skills`, and `~/.gemini/config/skills` for Antigravity.
  - Cursor and DeepSeek Harness also read some of the other folders. They count a skill with the same folder or name once.
  - The copy carries `managed-by: agent-hud` in its frontmatter. A folder of that name without it is never changed or removed.
  - At launch the app brings the skill up to date in every client that lists the server.

## Gemini Desktop on macOS

Use Customize → Connectors → Custom → Local MCP. Name the connector Agent HUD.
Use the absolute path of the current Agent HUD executable in quotes followed by
`--mcp --gemini-desktop`. Keep the app running with agent messaging enabled.
The connector only exposes `list_sessions`, `start_session` and `send_message`.
Gemini may restrict execution to connected folders. Full file access broadens the server's filesystem permissions.

Select `@Agent HUD` in a Gemini Task. Ask for a reply and include a distinctive phrase in your message.
The connector supplies that phrase as `task_hint` for local verification only. When Gemini caches an older schema without this field, the first 96 characters of the outgoing text must occur verbatim in the request.
Keep the originating task visible during the tool call. The Mac checks the live
Task against local conversation records. A verified reply is submitted as a new
turn in that Task, with no polling. Ambiguous calls, changed tasks and drafts
stop delivery. The binding expires after one hour or on restart.
Check the recipient before retrying a tool error. The message may already have arrived.
