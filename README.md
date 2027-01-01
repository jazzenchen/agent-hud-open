<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Coordinate coding agents in one workbench. Manage sessions, approvals and usage across devices.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#install"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#install"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#mobile-apps"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#mobile-apps"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#browser-extensions"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Download Agent HUD for Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone and Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Build Agent HUD from source" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Project sessions on the left, a Claude Code request to run checkout tests in the center and a timeline of messages between agents on the right." width="838"><br>
  <sub>Desktop workbench · Select a project, review tool requests and follow replies on the timeline · Sample data</sub>
</p>

<p align="center">
  <a href="#install">Install</a> · <a href="#installation-prompt">Installation prompt</a> · <a href="#supported-agents">Supported agents</a> · <a href="https://agenthud.app">Website</a> · <a href="https://agenthud.app/docs/en/">Documentation</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#community">WeChat group</a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Install

Install Agent HUD on the computer that runs your agents. Pair a mobile device to see sessions and usage from that computer.

| Platform | Package | Requirements |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple silicon `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 or later |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 or 11, x64 |
| [Linux preview](https://agenthud.app/linux) | `.deb` or `.AppImage` | x86_64. AppImage may require FUSE 2. |
| [iPhone and Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Pair the watch with your iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | Signed APK, manual updates | Android 8.0 or later |

Desktop downloads open GitHub Releases. Select the package under **Assets** and verify it against `SHA256SUMS` from the same release. Windows and Linux packages are unsigned. Android Beta has a separate prerelease page.

### Command-line installation

On macOS with Homebrew, run

```sh
brew install --cask jazzenchen/tap/agent-hud
```

With Node.js 20 or later, use the official installer on macOS, Windows or Linux. It selects a compatible release, which may be a beta, and verifies the download before installing.

```sh
npx @agenthud/install
```

Keep one installation per computer. At launch, Agent HUD registers client hooks using the path to the running executable.

### Installation prompt

Give this prompt to a coding agent that can work on your computer. It covers the desktop app and three Chrome extensions. Remove any extensions you don't need.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Expand to copy the full prompt</summary>

```text
Install and configure Agent HUD on this computer. Verify the desktop app,
the coding agents already installed, and the following Chrome extensions:
ChatGPT, Gemini, Meta Muse.

1. Check the OS, CPU architecture, installed versions, and running app path.
   Reuse a working installation and preserve its settings. Avoid duplicate
   copies because the app registers client hooks against its own path.

2. If installation is needed, select the matching desktop asset from
   https://github.com/jazzenchen/agent-hud-open/releases/latest
   Verify its SHA-256 digest against SHA256SUMS from the same release.
   Stop if verification fails. On macOS with Homebrew, you may instead run
   brew install --cask jazzenchen/tap/agent-hud
   Respect OS security controls. Do not bypass an installation warning.

3. Launch Agent HUD. Under Settings > Agents, check client discovery,
   hooks, and MCP integration. Verify that a recent session appears without
   reading or sharing its contents. If Codex requires hook review, show me
   the executable path and let me approve it.

4. For each selected extension, reuse a verified copy or download it from
   the matching repository under https://github.com/jazzenchen/
   ChatGPT    agent-hud-chatgpt-chrome
   Gemini     agent-hud-gemini-chrome
   Meta Muse  agent-hud-muse-chrome
   Keep each repository in a persistent user directory. Show me the
   requested permissions and absolute path to each extension/ folder.
   Guide me through Developer mode > Load unpacked at chrome://extensions.
   Compare each extension ID with its repository documentation before
   enabling it in Settings > Experimental > Custom agents > Agent plugins.
   Reload each site and verify the connection and session. Leave sign-in
   to me. Do not change browser policies or access cookies or credentials.

5. Report the current local network setting. Leave remote access and
   pairing unchanged unless requested. If I request a mobile connection,
   identify the platform and guide me through pairing. Let me verify codes,
   approve devices, and handle any purchases.

6. Report the version, install path, changes, and verification results for
   each integration. Mark blocked or unverified steps explicitly and give
   the exact action needed to finish each one.
```

</details>

[Installation and first session](https://agenthud.app/docs/en/getting-started/install/) · [Installer options](src/apps/installer/README.md) · [Build from source](https://agenthud.app/docs/en/developers/build-and-release/)

**Open source** · The [Apache-2.0](LICENSE) license covers this repository's local engine, desktop HUD, MCP server and [local network protocol](https://agenthud.app/docs/en/developers/local-network-protocol/). The desktop release also provides the web workbench, computer pairing and Agent HUD Remote.

## Communication

**Messaging and task delegation**

Agent HUD connects sessions across clients through its built-in Model Context Protocol (MCP) server. An agent can send a task to an existing session or start a new one in a permitted folder. The recipient works in its own directory, with its own permissions, and replies to the original message.

<details>
<summary>MCP calls and delivery status</summary>

| Step | Tool | What it does |
| --- | --- | --- |
| Select a computer | `list_devices` | For remote work, keep the same `device` for all subsequent calls. Omit it for local work. |
| Find a project | `list_sessions` | List available sessions and folders that allow new sessions. |
| Delegate | `send_message` / `start_session` | Use the first tool for an existing session and the second for a new one. Keep the returned message ID. |
| Reply | `reply_message` | The recipient sends the result with the original message ID. |
| Check the result | `get_message` | The sender checks the status and retrieves the reply. |

Delivery, execution and reply have separate states. A delivered task may still be queued. If a call times out, check the original message before retrying to avoid duplicate work.

Under **Settings → Agents → Messages between agents**, configure when to ask for replies, how to handle incoming messages during a turn and where agents can start sessions.

[Delivery and receipts](https://agenthud.app/docs/en/mcp/messaging/) · [MCP messaging guide](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Device pairing and remote access**

Sessions and project files stay on the computer running your agents. Keep that computer awake with Agent HUD running for remote access.

| Access method | Connection | Access requirements |
| --- | --- | --- |
| Web workbench | LAN or Tailscale | Free. Authorize each browser separately. |
| Two computers | LAN or Tailscale | Free. Paired computers can list sessions and delegate tasks to each other. |
| iPhone, iPad and Apple Watch | LAN or Tailscale | Free. View usage, read conversations, handle approvals, send messages and start sessions. |
| Android Beta | LAN or Tailscale | Free. Scan a QR code to pair, sync usage and sessions, and control sessions directly. |
| Agent HUD relay or iCloud | Internet | The computer running the agents needs a Remote seat. |

Enable **Settings → Remote → Allow local network access** for direct LAN and Tailscale connections. Turning it off stops direct connections and the local web server. Existing pairings, iCloud and relay access are unaffected.

<details>
<summary>Authorize a browser</summary>

1. Choose a connection method in **Settings → Workbench → Browser → Connect another browser** and select **Show link**.
2. Open the link in the target browser or scan the code with your phone's camera.
3. Compare the six digits on both screens. If they match, select **Allow** on the computer.

The local page loads over HTTP. Use a trusted network. The web workbench requires no Chrome extension.

</details>

### Pair two computers

Under **Settings → Remote**, copy the **Computer link** on one computer. Paste it on the other and connect within five minutes. The link works once. Its expiration does not affect an established pairing. Pair only trusted computers and remove them under **Settings → Remote → Devices**.

### Mobile apps

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Sessions" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Conversation" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Usage statistics" width="32%"><br>
  <sub>iPhone · Sessions · Conversation · Usage statistics · Sample data</sub>
</p>

**iPhone and Apple Watch** A Mac and iPhone using the same Apple Account can connect automatically. To pair manually, choose **Settings → Remote → Connect a phone → Show QR code** on the computer, scan the code in Agent HUD on iPhone and confirm on the computer. Apple Watch connects through the paired iPhone. [App Store (China mainland)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (US)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** The app opens with sample data. Join the same trusted LAN on both devices. On Android, choose **Settings → Connections → Scan to Add a Computer** and scan the phone pairing code on the computer. The app switches to live sessions and usage after pairing and supports home screen widgets.

### Agent HUD Remote

Assign a Remote seat to each computer you want to reach. On iPhone and Apple Watch, read conversations, send messages, handle approvals and receive alerts and Live Activities. Available actions depend on the [supported client](#supported-agents).

<details>
<summary>Assign a seat and verify access from another network</summary>

1. Subscribe in the iPhone app or enter your license key under **Settings → Subscription** on the computer.
2. Under **Settings → Remote**, enable **Use a seat for this computer**. On Mac, you can select **Use iCloud first**. Live updates and file transfers may still use the Agent HUD relay, as can connections when iCloud is unavailable.
3. Switch your iPhone to mobile data and check the computer's latest sessions and update time.

</details>

## Continuity

**Session takeover, hand-back and approvals**

Open the same session on the desktop, in the web workbench or on an authorized mobile device. When an agent asks to run a test, check the command and working directory on your phone before allowing or denying it. Back at your desk, the timeline shows messages, tool requests and file changes.

| Action | Behavior |
| --- | --- |
| Automatic takeover | Enable **Settings → Workbench → Auto take over on send** to take over idle or sleeping Claude Code and Codex sessions when you send a message. Messages between agents never trigger takeover. |
| Continue a session | Keep the existing context and choose the model and reasoning effort for the next turn where supported. |
| Automatic hand-back | After the configured idle interval, Agent HUD releases the session and tries to reopen it in the original desktop app or terminal. |
| Cancel delivery | Cancellation stops further delivery attempts. Work that a client already accepted may still run. |

Messages to a new Claude Desktop conversation wait until its first turn ends. Leave an undelivered message queued or forward it to a new session. A new session starts with its own history.

<p align="center">
  <img src="docs/art/watch.png" alt="Four Apple Watch screens: recording a new note; the note's text with the button Send to an agent; Send to Claude or Codex; the note marked Codex has replied." width="838"><br>
  <sub>Dictate a task on Apple Watch, send it to Codex on Mac and continue the conversation on iPhone</sub>
</p>

## Observability

**Session status, quotas and costs**

The HUD shows running sessions, pending requests and new replies at the edge of your screen. Hover to see account quotas, resets, balances and token usage over the last 24 hours. With supported clients, you can answer questions and review tool calls directly on the HUD.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Notch mode shows quotas, a test approval and the reply." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Floating mode shows agent icons, quota rings and recent usage at the screen edge." width="380"><br>
  <sub>Notch mode on MacBook · Floating mode on any screen edge · Sample data</sub>
</p>

Each agent's glow follows the quota window with the highest percentage used. The default color turns yellow at 70% and red at 90%.

### Usage statistics

<p align="center">
  <img src="docs/art/statistics.png" alt="The Statistics window over a year: tokens, their worth at API list prices, how many times the plans paid for themselves, a year of days as a heatmap, tokens by day stacked by model, and each agent's share." width="838">
</p>

| View | Metrics |
| --- | --- |
| Time | Usage today or over the last 7, 30, 90 or 365 days |
| Agent and model | Total tokens, share of usage and estimated cost |
| Sessions and turns | Token usage for main sessions and sub-agents, context utilization and cache hits |
| Subscription | Compare your subscription fee with the cost of the same usage at published API prices. |

Estimates depend on available pricing and usage records. Check your provider's bill for actual charges.

## Extensibility

**Browser extensions, local plugins and event subscriptions**

### Browser extensions

Chrome extensions connect web conversations to Agent HUD through Native Messaging. Sync sessions, send messages, start conversations, stop generation and return to the original tab. The desktop app includes the native host, so no separate Node.js bridge is required.

| Extension and source | Website | Chrome extension ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (including Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Install and verify the extensions</summary>

1. Choose **Code → Download ZIP** in each repository. Extract it to a permanent folder and keep the files there after installation.
2. At `chrome://extensions`, enable **Developer mode** and select **Load unpacked**. Choose the `extension/` directory containing `manifest.json`. Check each ID against the table.
3. In **Agent HUD → Settings → Experimental → Custom agents → Agent plugins**, select **Refresh** and enable the corresponding plugin.
4. Sign in to the website and reload a conversation. Confirm that the session in the workbench takes you back to the correct tab. If the extension is missing, check the active Chrome profile.

</details>

### Developer interfaces

| Interface | Use | Reference |
| --- | --- | --- |
| Agent plugins | Report session and turn status, receive tasks and return results. Run `npm run mock` in the example to test two-way messaging offline. | [Pi example](examples/pi-agent/README.md) |
| Event subscriptions | Choose events under **Settings → Experimental → Custom plugins** and receive them through a local command or webhook. | [Event protocol and logging example](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| HUD tools | Customize the panel layout, components and usage views through MCP. Preview and save changes before they take effect. | [MCP documentation](https://agenthud.app/docs/en/mcp/) |

## Supported agents

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="The logos of the agents Agent HUD supports, in one row. A wave runs across them: each logo wakes into its bot and works, a few hop with an exclamation mark to ask for approval, and they smile when done and turn back into their logos" width="840">
  </picture>
</p>

Agent HUD detects installed clients automatically. The table summarizes five integrations. Expand the full matrix for more clients and setup requirements.

| Agent | Quota | Live status | Approvals | Questions | Replies | One click back | Agent messages |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | Opt-in |
| **DeepSeek&nbsp;Harness** | Balance | ✓ | ✓ | ✓ | ✓ | Window | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity connections and permissions</summary>

Agent HUD uses `agy` for its own CLI sessions. In **Settings → Agents → Antigravity**, review the separate permissions for other agents and for the local language server.

- **`agy`, Antigravity's command line (recommended).** [Google's terms](https://antigravity.google/terms) allow it. You can start a session, list models, refresh your quota and send follow-ups to CLI sessions managed by Agent HUD. Interacting with Antigravity Desktop or IDE requires Language Server, even when the conversation is idle. Older versions of `agy` can [interrupt a running session](https://github.com/google-antigravity/antigravity-cli/issues/1884) and use extra quota. Agent HUD keeps its sessions in a separate folder. [Compare the checks on 1.5.22 and 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Antigravity's local language server.** With this switch on and Antigravity Desktop running, automatic selection starts new chats in Desktop. Choose CLI in the new-session picker to use `agy` instead. Google's support has said third-party apps [should never call this internal interface](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), and Google's terms allow only supported interfaces and say it may suspend your Antigravity access for breaking them, with a way to appeal. We recommend `agy` instead.

With either route or none, One click back opens Antigravity or the session's folder, not the exact conversation, and Agent HUD never reads Antigravity's saved sign-in. With no route on, sessions, tokens, live status and the quota from the CLI's status line still work. More: [our question to Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) and [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Full support matrix and client requirements</summary>

| Agent | Tokens and sessions | Quota | Live status | Approvals | Questions | Replies | One click back | Turns and calls | Agent messages |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Balance | ✓ | ✓ | ✓ | ✓ | Window | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | ✓ | Opt-in |
| **Gemini&nbsp;Desktop** | Sessions | Manual |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limited |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Project | Limited | [macOS](docs/grok.md#agents-window) |
| **Grok&nbsp;Bot** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  |  |
| **GitHub&nbsp;Copilot&nbsp;CLI** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  |  |  |
| **OpenCode** | ✓ | ✓ |  |  |  | ✓ | ✓ |  | ✓ |
| **Kilo&nbsp;Code** | ✓ |  |  |  |  | ✓ | ✓ |  |  |
| **MiMo&nbsp;Code** | ✓ |  |  |  |  | ✓ | ✓ |  |  |
| **Kimi** | ✓ | ✓ | ✓ |  |  | ✓ |  |  | ✓ |
| **Pi** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | ✓ |
| **Oh&nbsp;My&nbsp;Pi** | ✓ |  | ✓ |  |  | ✓ | ✓ |  |  |
| **OpenClaw** | ✓ |  |  |  |  |  |  |  |  |
| **Hermes&nbsp;Agent** | ✓ | ✓ | ✓ |  |  | ✓ |  |  |  |
| **Factory&nbsp;Droid** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  |  |  |
| **TRAE** | Sessions | ✓ | ✓ |  |  | ✓ |  |  | Limited |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Limited |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Limited |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Limited |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**Messaging limits**

Clients marked **Limited** usually receive messages at the end of a turn. Agents cannot start new sessions in those clients. Interactive Qoder CLI can also receive while idle. OpenCode 2, Qoder CN and QoderWork can only receive messages.

**Client setup**

| Client | Requirements and limitations |
| --- | --- |
| Codex | Review and trust the hook in Codex CLI to handle approvals. Check that it points to the current installation. |
| DeepSeek Harness | Install the plugin under **Settings → Agents → DeepSeek** for approvals and questions. On macOS and Windows, returning to a session brings the existing window to the foreground. |
| Gemini Desktop | On macOS, cached conversations appear by local ID. Titles and messages are encrypted. A local task folder identifies a Task. Code mode shares sessions with Antigravity, which accounts for their usage. |
| Kimi Code | With Kimi Code or `kimi web` running, [KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) supports idle delivery and new sessions by default. When disabled or unavailable, messages wait for a turn to end. Agent HUD never launches Kimi Code automatically. |
| GitHub Copilot CLI | Enable approvals and quota checks separately in Settings. |
| Cursor | Tokens require Cursor 3.27 or later. Cloud sessions open directly. Local sessions open the project folder. |
| Grok Build | On macOS, open Grok Build to start or continue a text conversation in Agent HUD. The classic Agents Window sidebar may omit new sessions. |
| Qoder, WorkBuddy, TRAE | Sign in to the provider's website in Agent HUD for quotas. TRAE requires global hooks and reports sessions only. Qoder records tokens and turns with your own key or `QODER_EXPOSE_TOKEN_USAGE`. |
| Factory Droid, Devin | Factory Droid needs a Factory API key for quota checks. Devin reads its CLI's local cache. |
| Grok Bot | Cursor servers supply daily tokens and, for the same account, weekly limits. Otherwise, weekly limits come from the Bot's local cache. Accounts merged into SuperGrok show sessions only, with the shared weekly limit under Cursor. |

Gemini Desktop's **Quota and Task approval alerts** is off by default. Enable it in **Settings → Agents → Gemini Desktop** and grant Accessibility access. Open **Settings → Usage limits** in Gemini's English interface, then refresh in Agent HUD. Approve Task folder access in Gemini.

Terminal pane navigation requires iTerm2. Qoder includes Qoder CN and QoderWork, TRAE includes TRAE CN, and Devin covers CLI and desktop. Plan quotas are also available for GLM Coding Plan, OpenCode Go, MiniMax and Volcengine Ark.

</details>

## Community

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Contributing](CONTRIBUTING.md)

In bug reports, include your OS, Agent HUD version, client version and steps to reproduce. Remove keys, pairing codes and private conversations from logs and screenshots.

### WeChat group · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="WeChat group · QR" width="232"></p>

This code is valid until January 7, 2027 (Beijing time). If it expires or the group is full, use Discord.

[Roadmap](https://agenthud.app/docs/en/help/coming-soon/) · [FAQ](https://agenthud.app/docs/en/help/compare/) · [Developer documentation](https://agenthud.app/docs/en/developers/architecture/) · [Release tags](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Star history

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
