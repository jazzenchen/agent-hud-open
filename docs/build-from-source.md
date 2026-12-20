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

**Client hooks and HUD tools.** A source build does not install client hooks, and does not add the HUD tools (the MCP server through which agents message each other) to your agents. It is a guard in the code, not a check against a server or a paid build: all the hook code is in this repository. Both are written into each agent's own settings (`~/.claude/settings.json`, `~/.codex/hooks.json` and the like) as a command that runs Agent HUD, so they must name a program that stays where it is. A build under `target/` moves with every build, and two copies that each wrote their own path would keep rewriting the agents' settings; Codex then marks its hooks as changed and skips them until you review them again in Codex. So the code that starts the app names that program (`HostOptions::canonical_executable`), and this repository's `main.rs` names none. Without hooks Agent HUD still shows sessions, tokens and quotas from each agent's own files, but approvals, questions and most replies stay in each agent's own prompt.

To give your own build hooks and HUD tools:

1. Build it, copy the app to a folder of your own outside `target/` (on macOS not on a disk image), and always start it from there.
2. In `src/apps/desktop/src-tauri/src/main.rs`, name the program inside that copy, then build and copy again:

   ```rust
   fn main() {
       agent_hud_host::run_with_options(
           tauri::generate_context!(),
           None,
           agent_hud_host::HostOptions {
               // macOS; on Windows the copy's `Agent HUD.exe`.
               canonical_executable: Some(
                   "/Users/you/Applications/Agent HUD.app/Contents/MacOS/Agent HUD".into(),
               ),
           },
       );
   }
   ```

3. Settings can then install each agent's hooks and HUD tools. They are refused from any other copy, and from a path under `target/`, a disk image or a translocated app.

Keep to one such copy. While it runs, another copy that installs hooks (an Agent HUD you installed, say) will not start; and each time you change which copy owns the hooks, its path is written into the agents' settings again, and Codex asks you to review its hooks again.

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
