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

Tools: `hud_snapshot`, `hud_refresh`, `hud_sessions`, `hud_session`, `hud_statistics`, `hud_capabilities`, `hud_set_preference`. Refresh returns the application’s cached facts. Statistics/session reads use the existing Runtime. Read tools do not install hooks, submit prompts or answer approvals. Write tools change only appearance/animation preferences and declare that they are not read-only. Unsupported product features remain unavailable and are listed by `hud_capabilities`.

Use an exact ID from `hud_sessions` with `hud_session({ id, messageTail: true, messageLimit: 10 })` to read up to ten recent messages. The end of the recorded log does not establish that the task is complete. To read from the beginning, omit `messageTail` and pass each advancing `nextMessageCursor` as `messageCursor` on the next call. A request with `messageTail: true` must omit `messageCursor`.

Agent messages are a tool group of the app's own: `list_sessions`, `list_models`, `send_message`, `start_session`, `list_sent_messages`, `get_replies` and `archive_sessions` let an agent message and start other agent sessions on this computer, see what it already sent, where its own client takes no messages read the replies to it, in a model the user names, and propose sessions to archive, which the user confirms on one card. Every agent that can take messages does by default; one whose vendor's terms limit this, or do not say, has a "Let other agents message …" switch on its page in Settings → Agents. The relay asks the app for that group's tools (`host_tools` over the same socket) at start and again every 15 seconds, and lists them while the group is on. It adds and removes them as the group is switched, and tells the client with `notifications/tools/list_changed`. Antigravity and DeepSeek Harness run one relay for all their sessions, so the group switched on later, or an app that was not running yet when the relay started, still reaches them. Each question opens its own connection to the app, so an app that quit and came back (an update, a reopen) is reached by the next one. While the app cannot be asked, the engine answers with the tools the app last listed, which the app keeps beside its socket (`tools/host-tools.json` in its data folder) whenever they change. So a running relay keeps its list, and a relay a client starts while the app is away lists them too: an update stops every relay, and Codex starts a new one at once but reads a relay's tools only when it starts it (its handling of `tools/list_changed` is off by default), so one that listed none would keep the session without them until Codex restarts. A call goes to the app as `host_tool` with its name, its arguments as given and `caller`, the agent session that called as its client names it: Codex puts the thread and turn in each call's `_meta` (`threadId`, `x-codex-turn-metadata.turn_id`), Antigravity its conversation (`antigravity.google/conversation_id`), OpenCode 2 its session from 2.1 on (`ai.opencode/sessionID`), and Claude Code starts the relay with `CLAUDE_CODE_SESSION_ID` in its environment. DeepSeek Harness names none and runs one relay per host for all its sessions, so for a call no client names the relay adds `parent`, the process that started it; the app finds the session from the note Agent HUD's Harness plugin in that host leaves while the call runs, and `parent` never reaches the tools. No argument the agent writes takes its place. While agent messages are on, the app keeps the socket open even with HUD tools off; HUD tools still answer only while their switch is on. `pnpm run test:mcp` runs the relay against a stand-in engine.

The relay registers itself with no client on its own. A client's page in Settings → Agents adds HUD tools to it only when the person clicks Add, and removes them with Remove (`src/crates/host/src/mcp_clients.rs`, `src/crates/platform/src/hud_tools`). Adding does two things:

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
