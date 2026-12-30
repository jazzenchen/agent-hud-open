# Build from source

**Requirements:** Node.js 24+, pnpm, a current Rust toolchain (1.90+), and [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
git clone https://github.com/jazzenchen/agent-hud-open.git
cd agent-hud-open
pnpm install
pnpm run check
pnpm run build:macos -- --bundle
```

Use `build:windows` or `build:linux` on those systems; each command builds only for the system it runs on. Tauri writes the app under `target/release/bundle`. To try the app without any agents, start it with `--demo`, which opens it on sample data.

**A patched Tao.** On macOS the HUD has to be a panel that never takes focus from the app you are using, and upstream Tao cannot create one yet ([tao#414](https://github.com/tauri-apps/tao/issues/414)). Until it can, the workspace takes `tao` from [a public fork](https://github.com/jazzenchen/tao/tree/agent-hud/nonactivating-panel) with one small commit on top of 0.37.1, pinned by revision in `Cargo.toml`; Cargo fetches it from GitHub on the first build. What the commit changes, and how to move it to a new Tao release: [Tao patch](tao-panel-patch.md).

**Preview.** This build is checked against the native Swift app, [agent-hud-native-open](https://github.com/jazzenchen/agent-hud-native-open) (formerly agent-hud-open), behavior by behavior, in the [parity ledger](parity/README.md). 

**Client hooks and HUD tools.** On macOS and Windows, the desktop app uses its own running executable for supported hooks and HUD tools (MCP). This works from any folder, including a build directory. At startup it can update the commands in your agents' settings. Use `--demo` to try a build without changing those settings.

If you switch copies, quit the first one before opening the next. Codex may ask you to approve new or changed hooks. In Codex Desktop, select **Review hooks** above the message box. In Codex CLI, run `/hooks`. Check the commands and approve only the Agent HUD hooks that point to the copy you intend to use.

On Linux, the source build leaves hooks and HUD tools unconfigured by default. To enable them, use `agent_hud_host::run_with_options` in `src/apps/desktop/src-tauri/src/main.rs` and set `HostOptions::canonical_executable` to the absolute path of your desktop executable outside `target/`. Rebuild and run that copy.

<details>
<summary><strong>Development</strong></summary>

| Command | Purpose |
| --- | --- |
| `pnpm run check` | Build the interface and MCP server, check the platform boundary and the parity ledger, type-check Rust |
| `pnpm test` | Run both Rust workspaces and the Node.js suites |
| `pnpm run test:core` | Run the main Rust workspace |
| `pnpm run test:acp` | Run the ACP helper's tests, a Cargo workspace of its own |
| `pnpm run test:node` | Test the UI, desktop scripts, MCP, installer and client plugins |
| `pnpm run test:browser` | Run Playwright regressions in [headless Chromium](development.md#run-the-workspace) |
| `pnpm run dev` | Run the interface in a browser at `http://127.0.0.1:1420` on live data (run `pnpm run engine:build` first) |
| `pnpm run build:macos` / `build:windows` / `build:linux` | Build the app for the system you are on |
| `pnpm --silent run mcp` | Run the MCP server over stdio |

The workspace layout, the MCP client configuration and the other commands are in [development](development.md). Code goes where [Contributing](../CONTRIBUTING.md) says: core computes, the interface displays, and each system's code stays in its own files.

</details>
