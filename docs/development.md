# Development

An independent monorepo for migrating Agent HUD to Tauri 2, React and a portable Rust runtime. **This is an implementation in progress, not full feature parity with the Swift app.** It uses its own settings and database. It reads legacy preferences once when its own settings are absent, and never writes the original usage database. Client hooks require explicit enablement and a delegated canonical executable.

All implementation code lives under `src/`:

```text
src/
  apps/
    desktop/             React workspace + Tauri shell
    mcp/                 MCP server (stdio) for agents
    acp/                 The ACP helper: drives agents over their protocol, a Cargo workspace of its own
  crates/
    agents/              One folder per client: descriptors, transcript parsers, account readers, hook formats
    core/                Portable ingestion, SQLite ledger, accounting, sessions and the snapshot
    runtime/             One application API composed from core and platform
    platform/            OS environment, source discovery, native actions, per-OS adapters
    host/                The Tauri host: windows, HUD panels, menu bar, collection thread, MCP tools
    hud/                 HUD presentation shared by the host: layout plans and the bot director
    lan/                 Local-network service for the iPhone app
    l10n/                Chinese and English strings
    engine/              JSON-lines CLI using that runtime
  packages/
    app/                 The windows: Settings, Statistics and sessions
    hud/                 The HUD
    ui/                  Components and theme
    protocol/            Shared snapshot types and capability manifest
    engine-client/       Node transport used by the development UI and MCP
    vite-config/         Shared Vite configuration
  fixtures/              Parity fixtures shared with the Swift app
  tooling/               Build entry points and repository checks
```

The root holds workspace manifests, lockfiles, documentation and build configuration. Rust `core` does not depend on Tauri, Swift, React or system frameworks. OS-specific operations belong to `platform`; desktop and MCP do not implement their own transcript readers or state machines. The desktop embeds one `runtime`. The ACP helper (`agent-hud-acp`) is the only program that links the Agent Client Protocol SDK. The SDK turns on `serde_json`'s `preserve_order`, and Cargo turns a feature on for every crate it builds together, so the helper has its own workspace and `Cargo.lock`: with it in the root one, Agent HUD's own JSON would no longer keep its keys sorted. It shares no crate with the app; they talk in lines of JSON (`wire.rs`, the same file on both sides, which a test compares). The app starts it with the first order and it ends with the app. MCP’s engine relay attaches to that running application’s local channel and never starts another collector; the browser development adapter uses a standalone engine.

Every native app and standalone engine takes the data directory's exclusive
lock before opening its database. A build that owns client hooks also takes
their shared lock; owning hooks never replaces the data lock. A second native
launch of the same executable brings the running app forward. An occupied or
unavailable lock prevents another collector from starting. To use browser
development while the native app runs, give the development engine its own
`AGENTHUD_DATA_DIR`. On Windows, when the desktop app owns client hooks, it
includes that override in Codex's PowerShell commands. Changing or clearing
the override changes the commands, so Codex may ask you to review them again.
The MCP app-channel relay takes neither lock and creates no collector.

## Run the workspace

Use Node.js 24+ and a current stable Rust toolchain. Dependency versions are pinned in `pnpm-lock.yaml` and `Cargo.lock`.

```sh
pnpm install
pnpm run engine:build
pnpm run dev
```

Open `http://127.0.0.1:1420`. Browser and native app startup both use **Live** data by default. The browser invokes the Rust CLI; the native app embeds the same runtime. A failed live connection stays an error; sample data is never substituted. `file://.../index.html` cannot run a Vite application.

Demo is enabled only by the native process argument `--demo`. Without that argument, a saved browser/demo preference has no effect. There is no UI switch into Demo.

A demo changes nothing in your agents. Its check in Settings looks into no client and shows every fitting in place, and the buttons that install or remove a plugin, the HUD tools or hooks are refused. A demo keeps its files in the app's own data folder, so a plugin it installed would report to a folder the app you normally run may not read.

```sh
pnpm run build             # React + MCP type/build checks
pnpm run desktop:build     # Compile the Tauri executable; does not launch it
pnpm test                  # Test both Rust workspaces and the Node.js suites
pnpm run test:acp          # Test only the ACP helper
pnpm run test:node         # Run the same Node.js suites as CI, including plugins
pnpm run test:browser      # Run the Playwright regressions in headless Chromium
pnpm --silent run mcp      # MCP stdio service; stdout is protocol-only
```

CI runs the browser tests separately. Before the first local run, use
`pnpm exec playwright install --only-shell chromium` or set
`PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` to an existing Chromium executable.

For an optional DeepSeek Harness compatibility check, set `AGENTHUD_TEST_DSH`
to the absolute path of an installed `@deepseek-ai/dsh/lib/bin.js` and run
`pnpm run test:plugins` with a compatible Node runtime. The check reads all
frames of each compressed session log, including on Node versions that
return one frame at a time (tested with 24.18.0, 24.19.0, 24.21.0 and 24.22.3).
The test starts a loopback web host with an empty temporary home. It registers
an in-process model with fixed replies through the installed Harness LLM API.
The real controllers list and select that model, start a session through a
symlink or Windows junction, handle a follow-up, and start another session in
a secondary folder. The test checks request IDs, replies and directories in
the compressed logs, workspace membership, host and session check-ins, and
the original model default. No model credentials are needed.

`pnpm run build:macos`, `pnpm run build:windows` and `pnpm run build:linux` build
on the matching host. They select the same shared runtime and that host's native
adapters, and reject a different host before starting compilation. See
[platform build commands](platform-builds.md); Windows/Linux execution and
provider acquisition are not yet qualified.

For MCP clients, launch the `tsx` binary with the absolute path to `src/apps/mcp/src/index.ts`, or use the configuration in [the MCP app](../src/apps/mcp/README.md). `AGENTHUD_ENGINE` can point to an installed engine executable; the local default is `target/debug/agent-hud-engine`.

Settings, Statistics and the floating HUD run as separate windows of the single running application. Preview builds keep client-hook installation disabled unless a delegated canonical executable path is provided, preserving existing client hook configurations.

## Implemented

- Source-based Apple-style Settings, token statistics, session list/details, and a separate transparent HUD. The three HUD modes share original dimensions and all original provider artwork. The full procedural and Clawd Bot state/clip/renderer systems and mark director are ported; authoritative session facts drive their work, attention and event states.
- Official shadcn component sources remain untouched; the shared `global.css` owns their Apple-style theme. React Bits handles content entry and Shaders renders the configurable HUD glow with a static fallback.
- All desktop platforms use the same Rust core. No Swift dependency or native Apple data service is launched.
- Claude Code and Codex local JSONL ingestion, streamed/cumulative token deduplication, incremental reads, bounded processing and SQLite checkpoints.
- The original 22-entry provider catalog, with independent installed/configured/usage evidence. Incremental JSONL, zstd, native SQLite, protobuf and local-cache readers are tracked independently of catalog detection.
- Real account readers follow the original client protocols: Claude Code `get_usage`, Codex `app-server` account/rate-limit reads, Cursor's existing account database and usage endpoint, DeepSeek's configured API balance, and the Antigravity CLI's status-line reports, with more on a route the person turns on (`agents::access::route`). Pi's existing ChatGPT OAuth account is included when usable. These background jobs publish actual quota windows, plans and balances; no prompt, login or client hook installation is performed. See [account ownership](accounts.md).
- Client hook formats, Unix request delivery/withdrawal/timeouts, Codex Desktop approvals/questions and HUD question/plan forms are implemented. Notifications reproject committed facts immediately without a transcript scan. Preview hook installation is still disabled without a delegated fixed executable; no current client configuration was changed. See [client hooks](client-hooks.md).
- Claude/Codex source turn/activity reducers expose actual session phases, tool calls/results, retry/error outcomes, explicit parent IDs and read-only question facts. Source timestamps, terminal guards and the original 120s/1800s freshness rules apply. Version 4 checkpoints add complete model-attributed meter events; old checkpoints require a verified history import or bounded replay.
- SQLite stores quota samples, canonical call events and model buckets separately from the bounded UI turn list. Quota, Burn rate, Reply rate, Consumed and Cost use those facts. Legacy samples require exact account identity; unknown cycles, prices or incomplete indexing stay explicit. See [the data boundary](accounts.md).
- Exact provider IDs, local session metadata, usage entries, activity buckets and persistent preferences.
- Tauri 2 window and tray lifecycle; title-free Overlay windows with app-owned drag regions, per-screen native HUD windows, input regions and edge placement; platform-specific transcript reveal actions.
- macOS physical-notch measurements and stable screen UUIDs. Display preferences, panel content switches/order/width and comfortable/normal/compact spacing are independent by screen. Disconnected windows are retired, while their saved settings remain available after reconnecting.
- One application-owned Rust collector publishes snapshots to all windows. Closing or hiding Settings does not stop collection or start another collector. Cached bootstrap reads and manual requests run off the UI thread.
- Native cursor samples drive hover enter/leave independently of WebView mouse delivery. Every HUD surface is solid, with a per-screen transparency; there is no glass material. The menu bar uses the original notch silhouette, highest measured quota and native actions; its data and visibility follow the main store.
- MCP attaches to the running native app when Settings → Agents → "Let agents arrange the HUD" is on (off by default). Snapshot/refresh reads reuse its cache; statistics and sessions query its existing ledger. The original panel/style/app draft tools, explicit user Save/Discard, masked native pictures and client setup are included. A disabled or absent app returns an error without starting another collector.
- Agent HUD's Claude Code plugin (`crates/platform/src/claude_plugin`, host `crates/host/src/claude_plugin.rs`) is installed and removed only from its page in Settings → Agents (Claude Code CLI's or Claude Desktop's), with Claude Code's own `claude plugin install`/`uninstall`. Each session that loaded it checks in to a shared folder every 5 seconds (20-second reachability); the HUD's answer to a Claude desktop question is left there as the user's next message and submitted once the session is idle. "Answer questions" on the plugin's row (`settings.claudeAnswers`, on by default) decides whether those questions are answerable on the HUD, and "Send messages" (`settings.claudeMessages`, on by default) whether messages from Agent HUD go into Claude Code sessions through the same folder ([agent messages](agent-messages.md)). A product build may name the folder (`ProductExtension::claude_plugin_paths`), so its own messages reach the same plugin, and add switches of its own to the row.
- Agent HUD's DeepSeek Harness plugin (`crates/platform/src/deepseek_plugin`, host `crates/host/src/deepseek_plugin.rs`) is installed and removed only from DeepSeek's page in Settings → Agents: one module (`agent-hud.mjs`, only Node's own modules and Harness's `ctx`) and one marked row in `$DSH_HOME/cordis.patch.yml` that loads it, which every Harness host picks up live, the Desktop app's included. The row's id carries the module's version and a hash of the app's folder, and the file's name the version, since Harness keeps running the old module under an id it knows; at launch an installed plugin whose module changed is written again. It shares a folder with the app:
  - Every open session checks in every 5 seconds (as the Claude Code plugin does), and words left for it are queued as its next message through Harness's session controller. "Send messages" on the plugin's row (`settings.deepseekMessages`, on by default) decides whether any message from Agent HUD goes into a Harness session.
  - While a session calls one of Agent HUD's MCP tools, the plugin leaves a note of the call. Harness runs one relay per host, so the relay sends its parent process with a call no client names, and the app matches the note (`host_tool`'s `caller`).
  - The questions and approvals a session waits on go to the HUD beside Harness's own cards, through the waterfalls `user-questions/request` and `approval/request`. Whichever is answered first wins and the other card goes away. A host with no window can be answered on the HUD while the app runs.
  - Each host's check-in says whether Harness loaded Agent HUD's MCP tools, and each session's whether it sees them (`agent-hud-tools.mjs`), from Harness's loader, profile and tools services, read where each Harness version has them; `docs/agent-messages.md` says what the app does with it.
  - Every listener, timer and promise in the module catches its own errors: one throw out of a timer stops the whole Harness host, and the Desktop app loads the module again at every launch.
- Agent messages (`crates/messaging`, host `crates/host/src/messages.rs`, sending through `crates/platform/src/delivery`) let one agent session message or start another Claude Code, Codex, Antigravity (on a route the person turned on) or DeepSeek Harness session through the MCP tools `list_sessions`, `list_models`, `send_message` and `start_session`, in a model the user names or else the client's own choice. They are off until Settings → Agents → "Let agents message each other" (`settings.agentMessages`) is on; the local tools channel then listens even with HUD tools off. See [agent messages](agent-messages.md).
- A product build that finds a newer version tells the host (`HostContext::update`, an `UpdateNotice` with the version and a Settings page id; None takes it away). As Open's updater showed it, the menu bar's menu gets New Version… between Settings and Quit, and every HUD panel's footer an arrow beside Statistics in the system blue, titled "Update to <version>", which grows in (fades in with reduced motion). Either opens Settings on that page (`show_settings_page`; a product page that replaces it answers). HUD pages get the notice as `hud:update` and read it when they start (`hud_update_notice`); Settings takes a pending page the same way (`settings:page`, `take_settings_page`).
- Agent messages show each pass on every HUD as a paper plane flying between two agents' marks (`agent_hud_messaging::Flight`, sent to the windows as `hud:flight`). The layer (`packages/hud/src/scene/FlightLayer.tsx`, routes in `flight-route.ts`, keyframes in `flight-plan.ts`) exists only while a flight is under way and animates with Web Animations.

## Still to migrate

See [the parity ledger](parity/README.md) for a behavior-by-behavior comparison with agent-hud-native-open, the native Swift app. Remaining gaps include full visual/interaction comparison, rich conversation rendering, some native-client observers, API model-row controls, native Windows/Linux qualification and signed release configuration. A compiled adapter or passing synthetic fixture does not prove live endpoint or OS parity.

Transcript state follows the events a client actually wrote; without usable evidence it stays **unverified**, rather than being guessed from file modification times. Unknown costs and quotas are unavailable. Initial indexing reports partial totals until the pending files are read. Usage entries are not a promise of full conversation turns or fork-aware accounting parity. Windows and Linux source paths are implemented but still need verification on those operating systems; WSL sources are not automatically discovered.

## UI sources

The front end is four packages: `@agent-hud/ui` (components and theme), `@agent-hud/hud` (the HUD), `@agent-hud/app` (the windows) and `@agent-hud/protocol` (types); `src/apps/desktop` only mounts the app. shadcn/ui components are generated from the current registry into `src/packages/ui` (run the shadcn CLI there). The HUD rim is one WGSL shader drawn with WebGPU directly (`glow-gpu.ts`), with no shader library: it draws only when its size or uniforms change, the soft breathe is a compositor opacity animation over that frame, and moving effects draw at the original GlowAnimator rate. It uses a still neutral rim without quota readings or with reduced motion, and a CPU still without WebGPU. See [third-party notices](third-party.md).

See [platform ownership](platform-architecture.md) for shared processing versus operating-system adapters, and [the parity ledger](parity/README.md) for remaining migration differences.
