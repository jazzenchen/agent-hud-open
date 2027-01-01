# Platform boundary

[`NativePlatform`](src/lib.rs) resolves local directories, discovers clients and provides the operating system services used by the runtime. [`agent-hud-agents`](../agents/README.md) defines client formats and account readers. Core combines those readings with session state and the usage ledger. The [desktop host](../host/README.md) manages application windows and user interaction.

## Paths and discovery

[The OS selector](src/os/mod.rs) chooses the target adapter at compile time. [Data directory resolution](src/data_places.rs) honors `AGENTHUD_DATA_DIR` and handles migration from earlier installations. The [Windows adapter](src/os/windows/mod.rs) uses `data` under `~/.agenthud`. The old `app.agenthud.windows` folder is a [migration source](src/data_folder.rs).

| Adapter | Default data location | Native operations |
| --- | --- | --- |
| [macOS](src/os/macos) | `~/Library/Application Support/app.agenthud.mac` | Bundle lookup, LaunchServices, process inspection, Finder and legacy data import |
| [Windows](src/os/windows) | `~/.agenthud/data` | Registered packages, shortcuts, executable lookup, process inspection, Credential Manager and Explorer |
| [Linux](src/os/linux) | `$XDG_DATA_HOME/app.agenthud.linux` or `~/.local/share/app.agenthud.linux` | Desktop files, executable lookup, process inspection and directory reveal |

`source_roots` resolves the client sources declared for this OS. Discovery of a desktop application alone cannot establish that its session files, account or messaging channel are available. `NativePlatform::capabilities()` reports platform and reader validation separately from authentication and quota results. An adapter marked `unverified` can return real readings.

The [Windows Codex locator](src/os/windows/codex.rs) is shared by discovery and account reading. It checks the current user's registered package, the bundled executable and complete cached runtimes. It can use a matching relocated runtime under `%LOCALAPPDATA%/OpenAI/Codex/bin`. The presence of a shell shim alone does not establish an engine connection.

## Account reads and operating system access

[Account scheduling](src/accounts/schedule.rs) orders the reads. The [account host](src/accounts/host.rs) implements the readers' OS interface. [Engine connections](src/accounts/engine.rs) handle bounded JSON-lines reads, deadlines and child cleanup. Explicit [sign-in and credential changes](src/accounts/sign_in.rs) have separate entry points. See [data and sessions](https://agenthud.app/docs/en/developers/data-and-sessions/) for provider-specific behavior.

The editable command sources in `scripts/macos/`, `scripts/linux/` and `scripts/windows/` contain only fixed OS operations. They are embedded with `include_str!` at build time: edit the source and rebuild the corresponding host target. There is no runtime script-path setting or hot reload. Unix paths, UIDs and PIDs are separate argv values; Windows ancestry receives the caller PID through a dedicated environment variable. Values are never interpolated into script source. Process inspection is bounded and runs for account discovery or hook caller attribution, not on each HUD/input poll. Raw process output may contain a token and is never logged.

From the repository root, run `pnpm run check:platform` for the source boundary and `cargo check --locked -p agent-hud-platform` for the local target. Check other targets with their own Rust standard library and native toolchain. The [Windows workflow](../../../.github/workflows/windows.yml) covers native builds and tests. See [build and release](https://agenthud.app/docs/en/developers/build-and-release/) for interactive checks.

## Original Mac preference seed

`NativePlatform::legacy_preferences()` is a single read-only, Mac-only startup adapter. It reads the public `settings.v1`, `agents.v5` and `panelLayout.v2` JSON Data values from the original persistent defaults domain, and returns normalized `settings` plus `presentation`. Windows/Linux return no legacy seed. `Runtime::new_with_preferences(data_dir, read_accounts, initial_settings)` passes the app settings to Core's absent-file-only seed; the host seeds its own presentation owner only when its target is absent. Existing targets, including damaged ones, are not overwritten. Old defaults and credentials are never written.

The seed retains stable display UUIDs, saved current layouts, supported placement/glow values, public app preferences, original disabled live/reminder choices, provider order, quota row order and switches, and the hidden-account blacklist (including absent accounts). Third-party/unknown/private fields, credentials, previous layouts and drafts are discarded. The original four expanded-panel switches carry only their `false` values into every saved layout. Layout-specific order takes priority, then the original provider and row order. Hidden account identities remain a blacklist rather than becoming a list of today's visible accounts. Fully disabled API groups stay hidden without disabling collection; a mix of enabled/disabled model consumer rows inside an API balance still has no exact per-model balance representation. Alias identities not present in the acquired account facts cannot be guessed.

[Transcript reminders](src/hooks/reminders.rs) tell the runtime which client log to read. They carry no independent usage reading. Live reports are queued separately so a short turn is preserved even when several reminders point to one path.

## Explicit hook ownership and native interaction

On macOS and Windows, desktop builds use the running executable for supported hooks and [HUD tools](src/hud_tools). A different executable path can trigger a new review in Codex. Demo mode leaves client settings unchanged. Linux source builds require [explicit setup](https://agenthud.app/docs/en/developers/build-and-release/).

[Hook installation](src/hooks/install.rs) uses the client formatters and platform file operations to update owned entries. Quitting the app stops its listeners and observers. Removing a configured entry is a separate operation. See [client hooks](https://agenthud.app/docs/en/agents/hooks/) for activation and review.

- [Antigravity permissions](src/clients/antigravity/permissions.rs) come from a running language server. The [client descriptor](../agents/src/antigravity/mod.rs) marks the Windows and Linux channels as unverified. Desktop conversation navigation has its own [adapter](src/navigation).
- The [DeepSeek web observer](src/clients/deepseek/questions/observer.rs) confirms older Harness hosts with `host.describe` before reading their event streams. The [Harness plugin](src/deepseek_plugin) handles a separate integration with running hosts.
- [Local tools](src/local_tools/mod.rs) and hook callbacks use local IPC. Windows [named pipes](src/os/windows/pipe.rs) reject remote clients and use per-user access controls. The [custom agent bridge](src/hooks/custom_bridge/mod.rs) also has separate Unix and Windows transports.

## Session delivery

[Delivery capabilities](src/delivery/provider.rs) govern which clients can receive a message, wake an idle session or start a new one. A [start request](src/delivery/starts/mod.rs) can launch a process. Pi and OpenCode can start through their CLIs, while DeepSeek Harness needs its plugin in a running host. See [agent messaging](https://agenthud.app/docs/en/mcp/messaging/) for delivery status, retries and client requirements.

For Codex, the [queue adapter](src/delivery/codex/queue.rs) calls `thread/queue/add` through a short-lived `codex app-server`. An accepted queue entry can still be waiting for a turn. The [Codex driver](src/delivery/codex/mod.rs) handles inactive threads and the fallback when Desktop is absent. [Approval handling](src/delivery/codex/approvals.rs) tracks pending JSON-RPC requests on the connection that received them. On Windows the [shared Desktop route](src/delivery/codex/shared_windows.rs) uses a per-launch pipe.

## Windows credential access

After Copilot quota consent, the [Windows adapter](src/os/windows/secrets.rs) reads GitHub CLI's generic Credential Manager entry through `CredReadW`, with a 32 KiB blob limit and no credential enumeration, login, refresh or write. The exact target is `gh:github.com:`: [go-keyring composes `service:username`](https://github.com/zalando/go-keyring/blob/master/keyring_windows.go), and [GitHub CLI retains an empty-username token entry](https://github.com/cli/cli/blob/trunk/internal/config/config.go). Windows first uses environment tokens, then a token in the selected `hosts.yml`, then this global keyring fallback; per-account keyring selection is not implemented. Plaintext `hosts.yml` follows [GitHub CLI's directory precedence](https://github.com/cli/go-gh/blob/trunk/pkg/config/config.go): `GH_CONFIG_DIR`, `XDG_CONFIG_HOME/gh`, then Windows `APPDATA/GitHub CLI`, then `~/.config/gh`. Captured Windows environment keys retain the OS's case-insensitive lookup semantics.

New private Windows IPC directories explicitly set the owner to the token's user SID at creation, including under an elevated token whose default owner may be Administrators. Existing foreign-owned directories are still refused. Windows CI tests use isolated directories and one uniquely named synthetic Credential Manager entry per test, deleted after its read; the implementation work does not access installed client credentials. ZCode's `enc:v2` key is read the same way from the generic credential `<account>.<service>` (`service` is `ZCode Credential Encryption`, `account` the SHA-256 of the credentials file's path), which the `@napi-rs/keyring` bundled in ZCode 4.2.0 on Windows fills with the base64url key as UTF-16.
