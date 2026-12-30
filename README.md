<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>One workbench for your AI agents.</strong><br>
  On your screen. On your phone. On your wrist.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Download Agent HUD for Mac" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone and Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Build Agent HUD from source" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Website</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#community">WeChat group</a> · <a href="#supported-agents">Supported agents</a> · <a href="docs/README.md">Documentation</a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Agent HUD's page in a browser window at this computer's own address. On the left, the computer's sessions grouped by project, each with its agent's logo, a session started from another listed under it, and two marked 1 waiting. In the middle, a Claude Code conversation with a request to run the checkout tests and its Deny and Allow buttons, and under the reply box the model, thinking and permission choices. On the right, the Timeline tab: the session's turns on one line and its messages with other agents branching off it, with a +2 where more branches are folded together. At the lower left, each agent's quota or balance." width="838"><br>
  <sub>Every agent's sessions in one page, served by your own computer · Sample data</sub>
</p>

Your agents work on your computer. Agent HUD puts them in one place: see who is working and who is waiting, pick up a conversation, make the next decision. At your desk, and after you leave it.

## Install

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, with Homebrew
npx @agenthud/install                            # Mac, Windows or Linux, with Node.js
```

Or download the [release](https://agenthud.app/mac). If Agent HUD is useful to you, a star helps other people find it.

[Installation and first session](https://agenthud.app/docs/en/getting-started/install/)

## One workbench, in any browser.

**Every session, in one place.** The [release](https://agenthud.app/mac) serves the page above from your own computer. Open it on this computer, or on a phone, tablet or another computer on the same network.

- **See who is waiting**: every session, grouped by project, with its agent's mark.
- **Approve right there**: allow or deny a tool call, answer a question, reply, or start a new session.
- **Follow the work**: the plan as it advances, and what the agent changed in each file.

## On your screen.

**Your agents, at a glance.** The edge of your screen tells you who is still busy, who is done and who is waiting for you.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="A tour of Agent HUD at a MacBook's notch. The glow breathes in red, yellow and green quota segments. A hover opens the panel on Claude's and Codex's quotas, a DeepSeek balance, the last 24 hours of tokens and the sessions, and a click turns Claude's quotas into burn rates. Claude then asks to run the test suite and is answered with Allow once, and its reply arrives as a New reply reminder whose card offers Return to session" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="A tour of Simple mode on the left edge of a display. Five agent logos sit in quota rings, then show percentages and a balance. Hovering a logo writes that agent's quotas on one line, and a click opens Claude's card with its limits, burn rates and the 24-hour token bars. A permission request is answered with Allow once, a New reply reminder opens with Return to session, and the HUD is dragged to the top edge and back" width="380"><br>
  <sub>Notch mode at a MacBook's notch · Simple mode on any screen edge · Sample data</sub>
</p>

- **Glow**: one colour per agent, from its most used quota. Green, yellow from 70% used, red from 90%.
- **Hover**: quotas with their resets, balances, the last 24 hours of tokens, and the sessions.
- **Requests**: approve, deny or answer right on the HUD, then jump back to the session in one click.

## On your phone.

**Keep moving when decisions are needed.** On iPhone, check progress, read replies and continue the conversation. When an agent reaches something only you can decide, you answer it there.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD on iPhone. Home: Claude's weekly limit and a request waiting for approval. Sessions: today's tokens and the sessions by project, with a session started from another listed under it. A session's page with its Conversation, Timeline, Tasks and Changes tabs and the request in the conversation." width="838">
</p>

## On your wrist.

**Start from your wrist, continue on iPhone.** Raise your wrist and say an idea, and it becomes a session on the Mac at home. The reply comes back to your watch.

<p align="center">
  <img src="docs/art/watch.png" alt="Four Apple Watch screens: recording a new note; the note's text with the button Send to an agent; Send to Claude or Codex; the note marked Codex has replied." width="838"><br>
  <sub>A note spoken to Apple Watch becomes a Codex session on the Mac · Phone and watch away from home need <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## Let your agents talk to each other.

**Continue a conversation.** When Agent HUD manages a compatible Claude Code or Codex session, you can choose the model and reasoning effort for the next turn. **Hand back** tries to reopen the original client. If Claude Desktop is waiting for your first message, queued agent messages follow that first turn.

**Share the Codex Desktop app-server (experimental).** Sharing is on by default on macOS and Windows. If you turned it off under Settings → Agents → Codex, it stays off. You can steer and stop a turn while it runs on the shared server, even if you selected Desktop as the message source or originally created the thread in the CLI.

- **Windows** — Fully quit Codex Desktop from the system tray. Choose **Open Codex in shared mode** in Agent HUD each time you launch Desktop for sharing. Only that launch receives the connection address. An ordinary launch keeps the default connection. Some desktop tools may be unavailable in shared mode.
- **macOS** — Fully quit and reopen Codex Desktop. Agent HUD sets `CODEX_APP_SERVER_WS_URL` in the login environment for future launches and removes its override when you disable sharing or quit Agent HUD.

Turning off sharing or quitting Agent HUD leaves the daemon and any connected Codex window running. Fully quit Desktop and reopen it normally to return to its usual connection. [OpenAI documents app-server](https://developers.openai.com/codex/app-server/), but the desktop launch override is undocumented and can change.

**Messages waiting for you.** Queue a message for the original session, view the conversation, or send it to a new session without its history. **Cancel sending** stops further delivery attempts by Agent HUD. A message already accepted by the client may still run.

**Your agents use Agent HUD too.** Through its built-in MCP server, Claude Code can ask a Codex session to review a change and get the answer back, or start a new session and hand the task over.

- **A message, not the conversation**: only what the agent writes goes across. The project itself is the shared context.
- **Build your own UI**: tell an agent how you want the HUD to look, see the preview, and keep it with **Save**.

[Agents messaging each other](https://agenthud.app/docs/en/mcp/messaging/)

## Supported agents

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="The logos of the agents Agent HUD supports, in one row. A wave runs across them: each logo wakes into its bot and works, a few hop with an exclamation mark to ask for approval, and they smile when done and turn back into their logos" width="840">
  </picture>
</p>

Install and sign in to the agents you want to follow; Agent HUD finds them by itself. These four do everything:

| Agent | Quota | Live status | Approvals | Questions | Replies | One click back | Agent messages |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | Opt-in |
| **DeepSeek&nbsp;Harness** | Balance | ✓ | ✓ | ✓ | ✓ | Window | ✓ |

**Antigravity**

Agent HUD uses `agy` for its own CLI sessions. In **Settings → Agents → Antigravity**, review the separate permissions for other agents and for the local language server.

- **`agy`, Antigravity's command line (recommended).** [Google's terms](https://antigravity.google/terms) allow it. You can start a session, list models, refresh your quota and send follow-ups to CLI sessions managed by Agent HUD. Interacting with Antigravity Desktop or IDE requires Language Server, even when the conversation is idle. Older versions of `agy` can [interrupt a running session](https://github.com/google-antigravity/antigravity-cli/issues/1884) and use extra quota. Agent HUD keeps its sessions in a separate folder. [Compare the checks on 1.5.22 and 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Antigravity's local language server.** With this switch on and Antigravity Desktop running, automatic selection starts new chats in Desktop. Choose CLI in the new-session picker to use `agy` instead. Google's support has said third-party apps [should never call this internal interface](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), and Google's terms allow only supported interfaces and say it may suspend your Antigravity access for breaking them, with a way to appeal. We recommend `agy` instead.

With either route or none, One click back opens Antigravity or the session's folder, not the exact conversation, and Agent HUD never reads Antigravity's saved sign-in. With no route on, sessions, tokens, live status and the quota from the CLI's status line still work. More: [our question to Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) and [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>The other 25 agents, and what works with each</strong></summary>

| Agent | Tokens and sessions | Quota | Live status | Approvals | Questions | Replies | One click back | Turns and calls | Agent messages |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Balance | ✓ | ✓ | ✓ | ✓ | Window | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | ✓ | Opt-in |
| **Gemini&nbsp;Desktop** | Sessions | Manual |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limited |
| **Grok&nbsp;CLI** | ✓ | ✓ | ✓ |  |  | ✓ |  |  |  |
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

Gemini Desktop on macOS lists cached conversations by local ID and opens them in Gemini. A local task folder identifies a Task. Gemini encrypts titles and messages. **Quota and Task approval alerts** is off by default. Enable it in Agent HUD under **Settings → Agents → Gemini Desktop** and grant Accessibility access when prompted. To read quota, open **Settings → Usage limits** in Gemini’s English interface and refresh in Agent HUD. Code mode shares Antigravity’s sessions, counted once under Antigravity. With Accessibility enabled, HUD also alerts you to Task folder permission cards visible in Gemini. Approve or cancel in Gemini.

**Limited** messaging means a message goes in only when one of the session's turns ends: an idle session does not get it until you start another turn there.

**Kimi**: while the Kimi Code app or `kimi web` is open, an idle Kimi Code session takes a message at once and agents can start new Kimi Code sessions. This is on by default; turn off Kimi Code's KAP server in Settings → Agents → Kimi Code to stop it. Agent HUD uses [KAP, the protocol Kimi documents for other agents](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), and never starts Kimi Code itself. With it off, or with Kimi Code closed, a message goes in when one of the session's turns ends.

Also: the **GLM Coding Plan**, **OpenCode Go**, **MiniMax** and **Volcengine Ark** plan quotas. Qoder includes Qoder CN and QoderWork, TRAE includes TRAE CN, and Devin includes the CLI and Devin Desktop. Codex CLI approvals need its hook trusted in Codex (the Codex app's need nothing), DeepSeek Harness approvals and questions need Agent HUD's plugin (Settings → Agents → DeepSeek), and Copilot's approvals and quota are each turned on in Settings. Qoder's, WorkBuddy's and TRAE's quotas show once you sign in to the vendor's site in Agent HUD's own window. TRAE reports no tokens, so only its sessions show, and it runs Agent HUD's hooks once you turn on its global hooks. Qoder records tokens, and so its turns, only for a model on your own key or with `QODER_EXPOSE_TOKEN_USAGE` set. A jump back to a terminal pane needs iTerm2, and Cursor opens a cloud agent's chat but only a local chat's folder. DeepSeek Harness's one click back brings its desktop app's window forward on macOS and Windows, not the session itself; on Windows the link already names the session, for when Harness supports it. An agent marked Limited under [Agent messages](https://agenthud.app/docs/en/mcp/messaging/) takes a message only when one of its turns ends, not while idle, and cannot be started in a new session; only an interactive Qoder CLI session takes one while idle. OpenCode 2, Qoder CN and QoderWork take agent messages without sending them. Factory Droid's quota needs a Factory API key, and Devin's quotas come from its CLI's local cache. Cursor's tokens come from Cursor 3.27 or later. Grok Bot's bots run on Cursor's servers, which report each bot's daily tokens; an account merged into SuperGrok reports none, so only its sessions show. Grok Bot's weekly quota comes from the same servers when Cursor is signed in to the Bot's account, otherwise from the Bot's own cache, which it refreshes only while in use. An account merged into SuperGrok has one weekly limit for Cursor and Grok Bot, and Cursor's block shows it as Cursor does.

</details>

## Know your token usage.

**Quotas tell you how much is left. Token usage shows you how it was spent**: which agents, models and sessions, and how that changed over time.

<p align="center">
  <img src="docs/art/statistics.png" alt="The Statistics window over a year: tokens, their worth at API list prices, how many times the plans paid for themselves, a year of days as a heatmap, tokens by day stacked by model, and each agent's share." width="838">
</p>

| Dimension | What you can track |
| --- | --- |
| **Time** | Today, the last 7, 30 or 90 days, or a year. Every token stays on your computer. |
| **Agents&nbsp;and&nbsp;models** | Each agent's share, tokens and cost, and the models behind them. |
| **Sessions&nbsp;and&nbsp;turns** | A session's tokens with its sub-agents' part, context fill and cache hits. |
| **Cost&nbsp;and&nbsp;plans** | An estimate at list price, and what each plan's usage would cost at API prices. |

## Small footprint.

**A HUD runs all day, so staying light is part of the experience.** Measured on a real Mac while idle, not claimed:

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>about 7%</h3>of one CPU core</td>
    <td align="center" width="33%"><h3>about 240 MB</h3>of memory</td>
    <td align="center" width="33%"><h3>about 0.1 Wh</h3>over an 8-hour day</td>
  </tr>
</table>

Built with Tauri 2: a Rust core, a React interface, and a thin native layer for each system. macOS and Windows today; Linux in preview. [How it is measured](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Your agents, wherever you are.** On the same network everything marked ✓ is free. Remote carries it to any network through your own iCloud, and adds what is marked ★.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Quotas, balances, token statistics and sessions | ✓ | ✓ |
| Conversations, and messages to your agents | ★ | ★ |
| Tool calls, questions and plans | ★ | ★ |
| A spoken note that becomes a new session | ★ | ★ |
| Alerts and Live Activities | ★ | ★ |

<sub>✓ Free to use · ★ Needs a subscription</sub>

**Check out in the App Store**, inside the iPhone app: [China mainland](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [International](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Keep your data safe.

- **Read on your computer**: the records your agents already keep. Usage history stays in a local database.
- **Read from each vendor**: quotas and balances, with the agent's existing sign-in. No read sends a message to a model.
- **Uploaded**: nothing, by a build from this source.

What the release sends to your iPhone and Apple Watch, and how it is encrypted: [your data](docs/data.md).

## Community

Questions, ideas and bug reports are welcome on [Discord](https://discord.gg/cpTPDgWwXR), on [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), in the WeChat group, or in [issues](https://github.com/jazzenchen/agent-hud-open/issues).

Scan with WeChat to join **Agent Hud 交流 02**.

<p><img src="docs/art/wechat-group.png" alt="QR code for the Agent Hud 交流 02 WeChat group" width="220"></p>

Valid through December 31, 2026 (China time). If the code expires or the group is full, find me on Discord.

## More

[Coming soon](docs/roadmap.md) · [Common questions](docs/common-questions.md) · [Build from source](docs/build-from-source.md) · [Documentation](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [WeChat group](#community) · [Apache-2.0](LICENSE)

## Star History

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
