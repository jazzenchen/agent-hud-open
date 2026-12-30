# Pi Custom Agent Example for Agent HUD / Agent HUD Pi 自定义 Agent 示例

A minimal, zero-build Node.js (>=20) reference example showing how to connect a **Pi** (`pi --mode rpc`) agent to **Agent HUD**'s Custom Bridge v1 protocol (`custom-pi-example`) with full **bidirectional** support:

- **Upstream (Pi → Agent HUD)**: reports session/turn lifecycle events (`session.created`, `session.turn.started`, `session.turn.completed`, `session.turn.failed`, `session.turn.interrupted`, `session.waiting`, `session.ended`, `session.context.compacted`, `session.request.opened`) over Agent HUD's port-free Unix domain socket (`<data_dir>/custom-bridge.sock`), with automatic fallback to `~/.agent-hud/bin/agent-hud hook custom-pi-example`.
- **Multi-session headless Pi Agent Server (`src/session-pool.mjs`)**: starts with **0 idle `pi` child processes** in headless mode and spawns independent `PiRunner` (`pi --mode rpc`) sessions on demand in a `Map<sessionId, runner>` pool. Multiple sessions run concurrently without colliding; `interrupt` targets only the requested `session_id`; `SIGTERM`/`SIGINT` shuts down every session cleanly.
- **Downstream (Agent HUD → Pi)**: receives `send_message`, `start_session`, and `interrupt` commands from Agent HUD (including `attachments` saved to `os.tmpdir()/agent-hud-pi-attachments/...` and passed into the prompt), starts the Pi turn asynchronously and returns `command_result` `{ ok: true, session_id }` **immediately**; replies flow back asynchronously via `session.turn.completed` (`message`).
- **Reverse control (`hud_call` / `hud_result`)**: lets Pi call back into Agent HUD (`list_sessions`, `send_message`, `start_session`) directly from the REPL via `/hud list`, `/hud send <to> <text>`, and `/hud start <client> <text>`.
- **Icon & smart socket discovery**: ships a transparent 48×48 PNG icon (`assets/pi-icon-48.png`) sent in `hello.icon` and `--register` (`custom-agents.json`), and on macOS automatically prefers whichever of `app.agenthud.mac` or `app.agenthud.next` has an active `custom-bridge.sock`.
- **Offline `--mock` & `--smoke-test` modes**: test the entire bidirectional protocol without an LLM API key or local `pi` installation.

---

这是一个零构建、纯 Node.js（>=20）的参考示例，演示如何将 **Pi**（`pi --mode rpc`）作为自定义 Agent（`custom-pi-example`）接入 **Agent HUD** 的 Custom Bridge v1 完整双向协议：

- **上行（Pi → Agent HUD）**：通过无端口 Unix Domain Socket（`<data_dir>/custom-bridge.sock`）上报标准事件（`session.created`、`session.turn.started`、`session.turn.completed`、`session.turn.failed`、`session.turn.interrupted`、`session.waiting`、`session.ended`、`session.context.compacted`、`session.request.opened`）；若 socket 未启动，则自动降级调用 `~/.agent-hud/bin/agent-hud hook custom-pi-example`。
- **多会话无头 Pi Agent Server（`src/session-pool.mjs`）**：无头托管启动时保持 **0 个空闲 `pi` 子进程**，按需为每个 `start_session` / `send_message` 派生独立的 `PiRunner`（`pi --mode rpc`）实例并维护在 `Map<sessionId, runner>` 会话池中；多会话并发执行互不干扰，`interrupt` 仅中断目标会话，收到 `SIGTERM`/`SIGINT` 时统一清理所有会话。
- **下行（Agent HUD → Pi）**：监听来自 Agent HUD 的 `send_message`、`start_session`、`interrupt` 控制指令（支持将 `attachments` 落盘到临时目录并传入提示词），按 `session_id` 异步启动 Pi 回合并**立即**返回 `command_result`（`{ ok: true, session_id }`）；模型回复在回合结束时通过 `session.turn.completed`（`message`）异步回传给 Agent HUD。
- **反向调用（`hud_call` / `hud_result`）**：通过 REPL 命令 `/hud list`、`/hud send <to> <text>`、`/hud start <client> <text>` 反向调用 Agent HUD 的会话列表与跨 Agent 发送/启动能力。
- **图标与智能目录发现**：内置透明背景 48×48 PNG 图标（`assets/pi-icon-48.png`），在 `hello.icon` 与 `--register` 中自动携带；macOS 下自动优先连接存在活跃 `custom-bridge.sock` 的 `app.agenthud.mac` 或 `app.agenthud.next`。
- **离线 `--mock` 与 `--smoke-test` 模式**：无需配置 LLM API Key 或安装 `pi`，即可本地运行并验证完整双向协议。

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

    Bridge <-->|"NDJSON: hello (+icon), event,<br/>command (+require_reply/attachments),<br/>command_result (+reply), hud_call/hud_result"| Sock
    Bridge -.->|"Fallback if socket unavailable"| HookCLI
```

## Paths & Protocol / 路径与协议

Data directory (`<data_dir>`) lookup order:

1. `AGENTHUD_DATA_DIR` (or `AGENT_HUD_DATA_DIR`) environment variable
2. **macOS**: prefers whichever of `~/Library/Application Support/app.agenthud.mac` or `~/Library/Application Support/app.agenthud.next` has an active `custom-bridge.sock` (so both release builds and local dev builds work seamlessly)
3. **Linux**: `${XDG_DATA_HOME:-~/.local/share}/app.agenthud.linux`

Files used inside `<data_dir>`:

- **Bridge socket**: `<data_dir>/custom-bridge.sock`
- **Custom agent registry**: `<data_dir>/custom-agents.json` (JSON map of `"custom-<slug>"` → `{"name": "Pi Example Agent", "icon": "data:image/png;base64,..."}`)

NDJSON v1 frames:

```json
// 1. Handshake (agent -> HUD)
{"type":"hello","agent_id":"custom-pi-example","name":"Pi Example Agent","icon":"data:image/png;base64,...","version":1,"capabilities":{"send":true,"start":true,"interrupt":true,"focus":false,"quota":false,"hud_call":true,"files":true,"downloads":false}}

// 2. Upstream standard event (agent -> HUD)
{"type":"event","event":{"type":"session.turn.started","session_id":"s1","turn_id":"t1","prompt":"Run tests"}}

// 3. Downstream control command with attachments (HUD -> agent)
{"type":"command","id":"cmd-1","action":"send_message","session_id":"s1","text":"Summarize changes","attachments":[{"name":"notes.txt","mime":"text/plain","base64":"..."}]}

// 4. Immediate delivery acknowledgement (agent -> HUD; reply arrives asynchronously via session.turn.completed)
{"type":"command_result","id":"cmd-1","ok":true,"session_id":"s1"}

// 5. Reverse control call & result (agent <-> HUD)
{"type":"hud_call","id":"hud-1","method":"list_sessions","arguments":{}}
{"type":"hud_result","id":"hud-1","ok":true,"result":{"sessions":[...]}}
```

## Quickstart / 快速开始

### Option A (Recommended): Managed Local Agent Plugin (Zero Manual Terminal Launch)

### 方式 A（推荐）：托管本地 Agent 插件（无需手动开终端启动）

Agent HUD automatically discovers local agent manifests under `~/.agent-hud/agents/<name>/agent.json` and starts/stops them when enabled in Settings:

Agent HUD 会自动发现 `~/.agent-hud/agents/<name>/agent.json`，并在 Settings 中启用后自动拉起与停止进程：

```sh
mkdir -p ~/.agent-hud/agents
# Symlink (or `cp -r`) this example folder into ~/.agent-hud/agents/pi-agent:
ln -s "$(pwd)/examples/pi-agent" ~/.agent-hud/agents/pi-agent
```

Then open **Agent HUD → Settings → Experimental → Custom agents**, click **Refresh**, and click **Enable** on **Pi Example Agent**. Agent HUD spawns `node ./src/index.mjs` in headless background mode (`stdin: null`, `AGENTHUD_DATA_DIR` set automatically) and stops it cleanly when disabled or on app exit.

然后在 **Agent HUD → Settings → Experimental → Custom agents** 中点击 **Refresh** 并点击 **Enable** 启用 **Pi Example Agent**。Agent HUD 会以后台无头模式自动拉起进程并传入 `AGENTHUD_DATA_DIR`，禁用或退出应用时自动清理。

### Option B: Manual CLI & Offline Testing / 方式 B：手动 CLI 与离线测试

#### 1. Run the self-contained smoke test (no API key, does not touch user config)

运行内置端到端自测（无需 API Key，不会修改真实用户配置）：

```sh
cd examples/pi-agent
npm test
```

#### 2. Register `custom-pi-example` in Agent HUD

在 `<data_dir>/custom-agents.json` 中注册 `custom-pi-example`（含图标；也可在 Agent HUD **Settings → Experimental → Custom agents → Advanced · Manual setup** 中手动添加）：

```sh
npm run register
```

#### 3. Run in `--mock` mode (instant offline demo)

离线模拟模式（无需 API Key，支持本地输入与 Agent HUD 远程控制同时工作）：

```sh
npm run mock
# Optional: emit a sample session.request.opened tool approval during mock turns
node src/index.mjs --mock --demo-approval
```

#### 4. Run with real Pi (`pi --mode rpc`)

使用本地安装的 `pi`（如 `@mariozechner/pi-coding-agent` / `@earendil-works/pi-coding-agent`）：

```sh
# Ensure `pi` is on PATH (or pass --pi-bin /path/to/pi)
which pi
npm start
```

While running interactively, you can type normal prompts in the terminal **or** send messages / start sessions / interrupt turns directly from Agent HUD. Local slash commands:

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

## Files / 目录结构

- `agent.json` — Managed local Agent plugin manifest for `~/.agent-hud/agents/<name>/agent.json`
- `package.json` — ESM package metadata & scripts (`start`, `mock`, `register`, `check`, `test`)
- `assets/pi-icon-48.png` — Transparent 48×48 RGBA PNG icon (`π` + Agent HUD badge)
- `src/hud-bridge.mjs` — `HudBridge` Unix socket client, smart macOS socket discovery, `hello` (+icon & full capabilities), `hudCall()` (`hud_call`/`hud_result`), `agent-hud hook` CLI fallback, and `custom-agents.json` `{ name, icon }` registration helper
- `src/session-pool.mjs` — `SessionPool` (`Map<sessionId, runner>`) managing concurrent on-demand Pi sessions
- `src/pi-runner.mjs` — `PiRunner` (`pi --mode rpc` wrapper) and `MockPiRunner` (`--mock` offline engine) with `require_reply` and `attachments` materialization
- `src/index.mjs` — Headless server / interactive TTY REPL entrypoint (including `/sessions`, `/use`, `/hud list|send|start`), `--register`, and multi-session `--smoke-test`
