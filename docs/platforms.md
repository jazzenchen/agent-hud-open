# Agent HUD on macOS, Windows and Linux

What Agent HUD documents for **[0.6.5][release]**, checked on 2026-11-16, with the Linux column checked again on **[0.7.2][release-072]** on 2026-12-02 and some Windows rows tried on **[0.7.22][release-0722]** on 2026-12-26. macOS is the main release, Windows has an unsigned installer, and Linux is a test build. For what each agent supports, see [Supported agents](https://agenthud.app/docs/en/agents/supported/); for agent messages, [Agents messaging each other](https://agenthud.app/docs/en/mcp/messaging/).

## How to read the table

- **✓** works in the release download and has been tried on that system.
- **Preview** is in the Linux test build, with the limits its release notes list. It does not mean the feature has been tried.
- **Tried on 0.7.2** (Linux column only) was tried with the 0.7.2 `.deb` on one machine: Ubuntu 24.04, XFCE on X11, `LANG=C.UTF-8`. Other desktops and Wayland were not tried.
- **Tried on 0.7.22** (Windows column only) was tried with the 0.7.22 release installer on one machine: Windows 11 Home 26H2 (build 26300), English, one 7680×2160 display at 150% scaling, with Claude Code and Codex signed in. Rows without it were not tried there.
- **—** is not available on that system.
- **Not verified** is described in the code or the release notes but has not been tried on that system for this table.

The macOS column has been tried on the macOS release. The Windows and Linux columns are a source-based comparison, not a GUI acceptance report: **Not verified** means a documented capability, not a failed test or a confirmed working workflow. Some Windows rows were tried on 0.7.22, on the one machine above; the rest of the column was not. The 0.6.5 Linux packages had not been tried on a real Linux desktop; 0.7.2 was, on the one machine above.

The table describes the release downloads. A build from this repository can differ: it does not install client hooks, so approvals, questions and most replies stay in each agent's own prompt; Agent HUD Remote is release-only. See [Build from source][source-build]. Each row links versioned release notes, documentation or implementation; the live guides above may describe a newer version.

## Features

| Feature | macOS | Windows | Linux | Source |
| --- | :---: | :---: | :---: | --- |
| Install and updates | ✓; macOS 14+, Apple silicon or Intel; self-updates | Tried on 0.7.22: the x64 unsigned installer runs after SmartScreen's Run anyway, and not at all while Smart App Control is on; manual updates Not verified | Preview; `.deb` tried on 0.7.2; x86_64 unsigned AppImage or `.deb`; manual updates | [0.6.5 release][release], [Installer][installer] |
| HUD: Notch mode | ✓; hardware notch or a stand-in bar | Not verified; stand-in bar | Preview; tried on 0.7.2: under a top panel (XFCE) the resting stand-in bar is hidden, and pointing there still opens the panel; same compositor limits as Simple mode | [Screen modes][screen], [Notch setting][notch-setting], [Linux HUD][linux-hud] |
| HUD: Simple mode on any edge | ✓ | Top edge tried on 0.7.22; other edges Not verified | Preview; top edge tried on 0.7.2 (X11); Wayland needs wlr-layer-shell; X11 placement depends on the window manager | [Screen modes][screen], [0.6.5 release][release], [Platform builds][builds] |
| Quotas, balances and tokens | ✓; varies by agent | Tried on 0.7.22 with Claude Code and Codex quotas and tokens; other agents Not verified; no Claude desktop sign-in quota | Preview; Not verified; no Claude desktop sign-in quota | [Supported agents][agents], [0.6.5 release][release], [Shared readers][readers] |
| Approvals and questions on the HUD | ✓; supported clients and their setup required | Tried on 0.7.22: a Claude Code question answered from the panel; approvals and other clients Not verified; client and adapter dependent | Preview; Not verified; client and adapter dependent | [Screen requests][screen], [Supported agents][agents], [Platform builds][builds] |
| Reply reminders and Return to session | ✓; terminal-pane jumps need iTerm2 | Not verified; client and native navigation dependent | Preview; Not verified; client and native navigation dependent | [Screen requests and navigation][screen], [Supported agents][agents], [Platform adapters][adapters] |
| Agent messages: send and receive | ✓; supported clients and their setup required | Tried on 0.7.22 between a Claude Code session and a Codex session, with Agent HUD's plugin; other clients Not verified | Preview; tried on 0.7.2 between two Claude Code sessions, with Agent HUD's plugin; other clients Not verified | [Messaging overview][messages-overview], [Delivery and client limits][messages], [Platform adapters][adapters] |
| Agent messages: start a session | ✓; Claude Code, Codex, Antigravity or DeepSeek Harness | Tried on 0.7.22: a Claude Code session started a Codex session; other clients Not verified; Codex starts use its desktop app | Preview; Not verified; available clients and commands required | [Messaging overview][messages-overview], [Starting sessions][starts] |
| HUD tools (MCP) | ✓; layout, appearance, usage, sessions and statistics | Tried on 0.7.22 from Claude Code: layout drafts, screenshots, sessions and statistics | Preview; tried on 0.7.2 | [HUD tools][hud-tools], [Local MCP and capture adapters][adapters] |
| Statistics window | ✓ | Not verified | Preview; tried on 0.7.2: opens, but the mouse wheel does not scroll it ([#197][pr-197]) | [Statistics][statistics], [Shared readers][readers] |
| iPhone and Apple Watch over the local network | ✓; paired devices on the same network | Tried on 0.7.22: an iPhone paired on the same Wi-Fi, and reached the computer over Tailscale from mobile data; iPhone app 1.7.9+ | —; Linux has no secure identity for the local network yet, so pairing fails in the release too ([identity][linux-lan]) | [Supported hosts][desktop], [Mobile features][remote], [0.6.5 release][release], [Phone sharing adapter][adapters] |
| Agent HUD Remote (iCloud) | ✓; release-only; subscription required | — | — | [Remote and subscription features][remote], [0.6.5 release][release] |
| Web Remote in a browser on the local network, with the session timeline | Not verified | Not verified | —; needs the same local-network identity ([identity][linux-lan]) | [0.7.2 release][release-072], [Linux identity][linux-lan] |
| Languages | ✓; ten languages, or follow the system | Not verified; same language choices | Preview; Not verified; same language choices | [0.6.4 language addition][languages-release], [0.6.5 language choices][languages] |

## Limits to check before installing

- **Linux desktop:** gtk-layer-shell is required even on X11 (`libgtk-layer-shell0` on Debian/Ubuntu), and so is the tray's appindicator (`libayatana-appindicator3-1`); the `.deb` installs both, except 0.6.7's, which missed appindicator. GNOME on Wayland does not offer wlr-layer-shell, so the edge HUD is unavailable there. On X11, native HUD dragging is unsupported. One NVIDIA X11 machine (Ubuntu 25.04, driver 580.95.05, WebKitGTK 2.50.4) kept old frames on the transparent HUD after the panel closed; starting Agent HUD with `WEBKIT_FORCE_DMABUF_RENDERER=1 WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` cleared them there, at some CPU cost. Tried on that machine only. See [0.6.5][release] and [Platform builds][builds].
- **Agents and messages:** a platform entry does not promise every client feature. Cursor, TRAE, WorkBuddy, ZCode, Qoder and Kimi Code normally receive a message only when a turn ends; an interactive Qoder CLI session can also receive while idle. These clients cannot be started through `start_session`. Pi and OpenCode can receive while idle; OpenCode 2 can send from 2.1.0 on. The [versioned agent table][agents] and [delivery documentation][messages] give the remaining client limits and setup requirements.
- **Windows install:** the installer is unsigned. Smart App Control, where it is on, blocks it and offers no way to allow one app; a build from source is blocked the same way, at the first Cargo build script (`os error 4551`). Seen on 0.7.22, Windows 11 26H2. With Smart App Control off, SmartScreen asks once and Run anyway starts the installer.
- **Windows sessions:** 0.6.5 cannot check whether a Claude Code process still runs. If it exits without clearing its record, the displayed state can remain stale until Claude Code starts again. See the [Windows release notes][release].
- **Phone and watch:** local sharing and iCloud Remote are different. The release documents quotas, statistics and sessions on the same network without a subscription; conversations, messages, decisions and the watch-to-session workflow are subscription features. Mac sync requires iPhone app 1.7.2+; the Windows notes require 1.7.9+. Linux cannot share over the local network at all, in the release or a source build: it has no secure identity for the local network yet ([identity][linux-lan]), so pairing a phone fails with "This host has no installed secure LAN identity adapter", and Web Remote over the network, with its timeline, is unavailable. Through the relay, a browser needs a seat; that was not tried on Linux. iCloud Remote is macOS-only. See [Mobile features][remote], [Phone sharing adapter][adapters] and [0.6.5][release].
- **Languages:** English, Simplified Chinese, Traditional Chinese, Japanese, Korean, French, German, Spanish and Brazilian Portuguese, selected in Settings → General → Language. See the [release announcement][languages-release] and [0.6.5 choices][languages].

## When the HUD goes wrong on Windows

Agent HUD on Windows keeps `hud-windows.log` in its data folder, `%USERPROFILE%\.agenthud\data`: one line, with the time in UTC, for each WebView2 process failure in a HUD window, each change of the screens or of a HUD window's scale, and each display, DWM, sleep, display on or off and power source change Windows reports. It also notes when a HUD window had to be placed a second time because it took another screen's scale on the way, and when every HUD window was built again. That happens when WebView2's GPU process ends or DWM restarts its composition, as after a graphics driver reset, which can otherwise leave a HUD window as a black box until the app quits. A rebuild happens at most once every two minutes. The log holds no messages, sessions or account details, so attach it to an issue about the HUD, with `hud-windows.1.log`, the log before it, if there is one.

[release]: https://github.com/jazzenchen/agent-hud-open/releases/tag/v0.6.5
[installer]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/src/apps/installer/README.md
[source-build]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#build-from-source
[screen]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#on-your-screen
[agents]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#supported-agents
[messages-overview]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#let-your-agents-talk-to-each-other
[messages]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/docs/agent-messages.md#sending-into-a-session
[starts]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/docs/agent-messages.md#starting-sessions
[hud-tools]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#build-your-own-ui
[statistics]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#know-your-token-usage
[remote]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#agent-hud-remote
[builds]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/docs/platform-builds.md#host-prerequisites-and-limitations
[readers]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/docs/platform-builds.md#shared-readers-and-os-specific-operations
[adapters]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/docs/platform-architecture.md#where-operating-system-code-lives
[notch-setting]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/src/packages/app/src/settings/display/HUDSection.tsx#L42-L68
[linux-hud]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/src/crates/host/src/hud/linux.rs#L1-L8
[desktop]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/README.md#built-for-every-desktop
[languages-release]: https://github.com/jazzenchen/agent-hud-open/releases/tag/v0.6.4
[languages]: https://github.com/jazzenchen/agent-hud-open/blob/v0.6.5/src/packages/ui/src/format/language.ts#L10-L22
[release-072]: https://github.com/jazzenchen/agent-hud-open/releases/tag/v0.7.2
[release-0722]: https://github.com/jazzenchen/agent-hud-open/releases/tag/v0.7.22
[linux-lan]: https://github.com/jazzenchen/agent-hud-open/blob/v0.7.2/src/crates/lan/src/identity/linux.rs#L1-L10
[pr-197]: https://github.com/jazzenchen/agent-hud-open/pull/197
