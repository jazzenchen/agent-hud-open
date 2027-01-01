# Pi custom agent for Agent HUD / Pi 自定义 Agent 示例

This example connects `pi --mode rpc` to Agent HUD as `custom-pi-example` using Custom Bridge v1. It requires Node.js 20 or later and runs directly from source. Use macOS or Linux for the live bridge. The [Windows host](../../src/crates/platform/src/hooks/custom_bridge/windows.rs) uses a named pipe, while this [Node client](src/hud-bridge.mjs) opens a Unix socket.

本示例通过 Custom Bridge v1 将 `pi --mode rpc` 接入 Agent HUD，注册 ID 为 `custom-pi-example`。需要 Node.js 20 或更高版本，无需构建。示例使用 Unix 套接字，适用于 macOS 和 Linux。Windows 端使用命名管道，此示例尚未适配。

## Quickstart / 快速开始

### Test in isolation / 独立自测

From the repository root, run the syntax checks and `--smoke-test`. The test uses a temporary registry, socket and two mock sessions. It checks delivery acknowledgements, replies, attachments, targeted interruption and a reverse call. It requires no desktop app, Pi installation or API key.

在仓库根目录执行以下命令。自测使用临时注册表、套接字和两个模拟会话，验证投递确认、异步回复、附件、单会话中断及反向调用。无需启动 Agent HUD、安装 Pi 或配置密钥。

```sh
cd examples/pi-agent
npm test
```

### Managed plugin / 托管插件

1. Make `node` and `pi` available to the desktop app. Configure Pi for RPC use before starting a real session.
2. In **Settings → Experimental → Custom agents**, find **Agent plugins**, choose **Add local Agent…** and select the `examples/pi-agent` directory containing [agent.json](agent.json).
3. Review the name and choose **Add & Enable**. Check the connection status. The host starts `node ./src/index.mjs` with `AGENTHUD_DATA_DIR` set. In headless mode, the server waits for the first request before starting a Pi process.

请先配置 Pi，确保桌面应用可以找到 `node` 和 `pi`。打开 **设置 → 实验性 → 自定义智能体**，在 **智能体插件** 中点击 **添加本地智能体…**，选择 `examples/pi-agent` 目录。确认名称后点击 **添加并启用**，检查连接状态。托管模式会自动传入数据目录，收到首个请求后才启动 Pi 子进程。

The host also discovers `~/.agent-hud/agents/<name>/agent.json`. If you use this directory, choose **Refresh** and enable **Pi Example Agent**. Disable the managed plugin before running the same agent manually.

也可以将示例目录放在 `~/.agent-hud/agents/` 下，刷新列表并启用 **Pi Example Agent**。切换到手动运行前，请先停用同一个托管插件。

### Manual session / 手动运行

Run from `examples/pi-agent` with Agent HUD open. `npm run register` writes the name and icon to `custom-agents.json` in the selected data directory. Choose one runtime command. `--mock` replaces Pi only. Its events and `/hud` calls still reach the real app.

在 `examples/pi-agent` 目录中执行。`npm run register` 会将名称和图标写入所选数据目录的 `custom-agents.json`。注册后任选一种启动方式。`--mock` 只模拟 Pi，仍会向运行中的 Agent HUD 上报事件并执行 `/hud` 指令。

```sh
npm run register
npm run mock
```

For a real session, run `npm start` instead of `npm run mock`. Use `node src/index.mjs --pi-bin /path/to/pi` for an explicit executable. To simulate an approval request, use `node src/index.mjs --mock --demo-approval`.

真实会话用 `npm start` 启动。可通过 `--pi-bin` 指定 Pi 路径，模拟模式下可用 `--demo-approval` 生成审批请求。

### Interactive commands / 交互命令

With an interactive terminal, the example starts one session immediately. Use `/status` to check the bridge and `/sessions` to see the active session before sending a prompt.

在交互式终端启动时，示例会立即创建一个会话。输入 `/status` 检查连接，用 `/sessions` 确认当前会话。

- `/new [title]` — spawn a new Pi session (keeps existing sessions alive)
- `/sessions` — list all active Pi sessions in the pool
- `/use <session_id>` — switch the REPL's active Pi session
- `/abort` — interrupt the active session's turn
- `/approval` — emit a sample `session.request.opened` permission request
- `/hud list` — list Agent HUD sessions via `hud_call` (`list_sessions`)
- `/hud send <to> <text>` — send a message to another Agent HUD session via `hud_call` (`send_message`)
- `/hud start <client> <text>` — start a session on another Agent HUD client via `hud_call` (`start_session`)
- `/status` — inspect bridge connection, capabilities, and session pool status
- `/quit` — emit `session.ended` for all sessions and exit

## Architecture / 架构

```mermaid
flowchart LR
    subgraph Local["examples/pi-agent (Multi-Session Pi Server, Node.js >= 20)"]
        CLI["src/index.mjs<br/>Headless Server / TTY REPL"]
        Pool["src/session-pool.mjs<br/>Map&lt;sessionId, PiRunner&gt;<br/>(0 idle procs in headless mode)"]
        Runner["src/pi-runner.mjs<br/>PiRunner (pi --mode rpc)<br/>or MockPiRunner (--mock)"]
        Bridge["src/hud-bridge.mjs<br/>NDJSON v1 Bridge Client"]
        CLI <--> Pool
        Pool <--> Runner
        Runner <--> Bridge
        Pool <--> Bridge
    end

    subgraph HUD["Agent HUD Host"]
        Sock["&lt;data_dir&gt;/custom-bridge.sock<br/>(Unix Domain Socket, port-free)"]
        HookCLI["~/.agent-hud/bin/agent-hud hook<br/>(Automatic Upstream Fallback)"]
        Core["Standard Hook Pipeline<br/>+ Outbound Command Router<br/>+ hud_call Dispatcher"]
        Sock <--> Core
        HookCLI --> Core
    end

    Bridge <-->|"NDJSON: hello (+icon), event,<br/>command (attachments),<br/>command_result, hud_call/hud_result"| Sock
    Bridge -.->|"Fallback if socket unavailable"| HookCLI
```

## Paths & Protocol / 路径与协议

`--data-dir` overrides `AGENTHUD_DATA_DIR` and its alias `AGENT_HUD_DATA_DIR`. Without an override, the example checks these locations.

- **macOS** — `~/Library/Application Support/app.agenthud.mac` and the legacy `app.agenthud.next`. It checks for `custom-bridge.sock` first, then for an existing directory. A socket file alone does not confirm a live connection.
- **Linux** — `${XDG_DATA_HOME:-~/.local/share}/app.agenthud.linux`.

Use `/status` to check connectivity. If the socket is unavailable, the example can forward [standard events](https://agenthud.app/docs/en/extensibility/event-subscriptions/) through `~/.agent-hud/bin/agent-hud hook custom-pi-example`. Set `AGENTHUD_CLI` to override the executable. Commands and `hud_call` require a live bridge.

数据目录优先使用 `--data-dir`，其次是环境变量，再按平台查找。可用 `/status` 检查连接。套接字不可用时，示例可通过命令行上报事件，接收控制指令和执行反向调用都需要桥接连接。

The bridge exchanges one JSON object per line. After `hello`, the host can send `start_session`, `send_message` and `interrupt`. A successful `command_result` acknowledges receipt. The reply arrives later in `session.turn.completed`. Attachments are written under `os.tmpdir()/agent-hud-pi-attachments/` and their paths are included in the prompt.

每行传送一个 JSON 对象。`command_result` 表示已接受指令，回复稍后通过 `session.turn.completed` 返回。附件会写入系统临时目录，提示词中包含附件路径。

```jsonl
{"type":"command","id":"cmd-1","action":"send_message","session_id":"s1","text":"Summarize changes"}
{"type":"command_result","id":"cmd-1","ok":true,"session_id":"s1"}
{"type":"hud_call","id":"hud-1","method":"list_sessions","arguments":{}}
{"type":"hud_result","id":"hud-1","ok":true,"result":{"sessions":[]}}
```

## Files / 目录结构

- `agent.json` — Managed local Agent plugin manifest for `~/.agent-hud/agents/<name>/agent.json`
- `package.json` — ESM package metadata & scripts (`start`, `mock`, `register`, `check`, `test`)
- `assets/pi-icon-48.png` — Transparent 48×48 RGBA PNG icon (`π` + Agent HUD badge)
- `src/hud-bridge.mjs` — `HudBridge` Unix socket client, macOS socket discovery, `hello` (+icon & full capabilities), `hudCall()` (`hud_call`/`hud_result`), `agent-hud hook` CLI fallback, and `custom-agents.json` `{ name, icon }` registration helper
- `src/session-pool.mjs` — `SessionPool` (`Map<sessionId, runner>`) managing concurrent on-demand Pi sessions
- `src/pi-runner.mjs` — `PiRunner` (`pi --mode rpc` wrapper) and `MockPiRunner` (`--mock` simulated engine) with attachment handling
- `src/index.mjs` — Headless server / interactive TTY REPL entrypoint (including `/sessions`, `/use`, `/hud list|send|start`), `--register`, and multi-session `--smoke-test`
