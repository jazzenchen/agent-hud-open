<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  在同一工作台编排多个 AI 编程智能体，跨设备管理会话、审批与用量。
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#安装"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#安装"><img src="docs/badges/windows-linux.svg" alt="Windows 与 Linux 预览版" height="22"></a>
  <a href="#移动端"><img src="docs/badges/ios-watch.svg" alt="iPhone 与 Apple Watch" height="22"></a>
  <a href="#移动端"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#浏览器插件"><img src="docs/badges/chrome.svg" alt="Chrome 扩展" height="22"></a>
  <a href="https://agenthud.app/docs/zh/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust 与 Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0 许可证" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.zh-CN.svg" alt="下载 Mac 版 Agent HUD" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.zh-CN.svg" alt="下载 Windows 版" width="162" height="36"></a>
  <a href="https://apps.apple.com/cn/app/agent-hud/id6812113619?uo=4"><img src="docs/buttons/app-store.svg" alt="从 App Store 获取 iPhone 与 Apple Watch App" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="下载 Android Beta 签名 APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/zh/developers/build-and-release/"><img src="docs/buttons/source.zh-CN.svg" alt="从源码构建 Agent HUD" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.zh-CN.png" alt="工作台左侧按项目排列会话，中间是 Claude Code 申请运行结账测试的审批卡片，右侧时间线显示智能体之间的消息与回复。" width="838"><br>
  <sub>桌面发行版的工作台 · 按项目选择会话，审批工具调用，沿时间线查看回复 · 示例数据</sub>
</p>

<p align="center">
  <a href="#安装">安装</a> · <a href="#安装-prompt">安装 Prompt</a> · <a href="#支持的-agent">支持的 Agent</a> · <a href="https://agenthud.app">官网</a> · <a href="https://agenthud.app/docs/zh/">文档</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#社区">微信群</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## 安装

将桌面端安装在运行智能体的电脑上。移动端通过配对访问桌面端提供的会话和用量数据。

| 平台 | 安装包 | 系统要求 |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple 芯片选 `arm64.dmg`，Intel 选 `x86_64.dmg` | macOS 14 及以上 |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 或 11，x64 |
| [Linux 预览版](https://agenthud.app/linux) | `.deb` 或 `.AppImage` | x86_64，AppImage 可能需要 FUSE 2 |
| [iPhone 与 Apple Watch](https://apps.apple.com/cn/app/agent-hud/id6812113619) | App Store | 手表需与 iPhone 配对 |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | 签名 APK，手动更新 | Android 8.0 及以上 |

桌面端下载链接指向 GitHub Releases。在对应版本的 **Assets** 中选择安装包，按同一版本的 `SHA256SUMS` 校验文件。Windows 和 Linux 安装包未签名。Android Beta 使用独立的预发布页。

### 命令行安装

macOS 可使用 Homebrew。

```sh
brew install --cask jazzenchen/tap/agent-hud
```

已安装 Node.js 20 或更高版本的系统可使用官方安装器。安装器自动选择适用版本，可能包含测试版，并在安装前校验文件。

```sh
npx @agenthud/install
```

在同一台电脑上保留一个安装路径。Agent HUD 启动时会将客户端回调指向当前可执行文件。

### 安装 Prompt

将以下英文指令交给具有本机操作权限的编程智能体。默认安装桌面端和三个 Chrome 扩展，可按需删减扩展列表。

<details>
<summary><strong>Install and configure Agent HUD</strong> · 展开复制完整指令</summary>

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

[安装与首次接入](https://agenthud.app/docs/zh/getting-started/install/) · [安装器参数](src/apps/installer/README.md) · [从源码构建](https://agenthud.app/docs/zh/developers/build-and-release/)

**开源范围**　[Apache-2.0](LICENSE) 许可覆盖本仓库中的本地引擎、桌面 HUD、MCP 服务和[局域网协议](https://agenthud.app/docs/zh/developers/local-network-protocol/)。下文的网页工作台、电脑间配对与 Agent HUD Remote 由桌面发行版提供。

## Communication

**智能体间通信与任务委派**

Agent HUD 通过内置的 Model Context Protocol（MCP）服务连接不同客户端的会话。发起方可以向已有会话发送任务，也可以在目标客户端允许的目录中创建会话。接收方在自己的工作目录和权限范围内执行任务，并将回复关联到原消息。

<details>
<summary>MCP 调用流程与投递状态</summary>

| 阶段 | 工具 | 行为 |
| --- | --- | --- |
| 选择设备 | `list_devices` | 跨设备调用时选择目标，后续请求沿用同一 `device`。本机调用可省略。 |
| 定位项目 | `list_sessions` | 查询可用会话和允许新建会话的目录。 |
| 委派任务 | `send_message` / `start_session` | 分别用于已有会话和新会话，保留返回的消息 ID。 |
| 关联回复 | `reply_message` | 接收方使用原消息 ID 返回结果。 |
| 查询结果 | `get_message` | 发起方查询执行状态并读取回复。 |

投递、执行和回复是独立状态。已送达的任务可能仍在排队。查询超时后，应先核对原消息的状态，避免重复执行。

**设置 → 智能体 → 智能体互发消息**可配置回复要求、运行中轮次的消息插入策略和新会话允许使用的目录。

[消息投递与回执](https://agenthud.app/docs/zh/mcp/messaging/) · [MCP 使用指南](https://agenthud.app/docs/zh/mcp/messaging/)

</details>

## Connectivity

**设备配对与远程访问**

会话与项目文件保留在运行智能体的电脑上。远程操作要求该电脑保持唤醒，且 Agent HUD 正在运行。连接方式决定网络要求和授权范围。

| 访问方式 | 连接条件 | 授权范围 |
| --- | --- | --- |
| 网页工作台 | 局域网或 Tailscale 直连 | 免费。浏览器需单独授权 |
| 电脑间协作 | 局域网或 Tailscale 直连 | 免费。配对后双方可读取会话和委派任务 |
| iPhone、iPad 与 Apple Watch | 局域网或 Tailscale 直连 | 免费。可查看用量、阅读对话、处理审批、发送消息与新建会话 |
| Android Beta | 局域网或 Tailscale 直连 | 免费。扫码配对，同步用量和会话并支持直接交互控制 |
| Agent HUD 中继或 iCloud | 通过互联网连接 | 运行智能体的电脑需占用 Remote 名额 |

局域网与 Tailscale 直连需要开启**设置 → 远程 → 允许局域网访问**。关闭此选项会停止直连与本机网页服务，保留已有配对。iCloud 和中继连接不受此开关影响。

<details>
<summary>网页工作台授权</summary>

1. 在**设置 → 工作台 → 浏览器 → 连接其他浏览器**中选择连接方式，点击**显示链接**。
2. 在目标浏览器中打开链接，或使用手机相机扫码。
3. 核对浏览器与桌面端显示的六位数字。确认一致后，在桌面端点击**允许**。

局域网网页使用 HTTP，仅限可信网络。使用网页工作台无需安装 Chrome 扩展。

</details>

### 配对两台电脑

在一端的**设置 → 远程**复制**电脑配对链接**，五分钟内在另一端粘贴并连接。链接仅可使用一次，过期不会撤销已建立的配对。仅配对受信任的电脑，可在**设置 → 远程 → 设备**中移除设备。

### 移动端

<p align="center">
  <img src="docs/art/ios-sessions.zh-CN.png" alt="iPhone 会话列表" width="32%">
  <img src="docs/art/ios-conversation.zh-CN.png" alt="iPhone 会话详情" width="32%">
  <img src="docs/art/ios-stats.zh-CN.png" alt="iPhone 用量统计" width="32%"><br>
  <sub>iPhone · 会话列表、对话与用量统计 · 演示数据</sub>
</p>

**iPhone 与 Apple Watch**　使用同一 Apple 账户的 Mac 和 iPhone 可自动连接。手动配对时，在桌面端选择**设置 → 远程 → 连接手机 → 显示二维码**，使用 iPhone 端 Agent HUD 扫码并在电脑上确认。Apple Watch 通过配对的 iPhone 接入。[中国区 App Store](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [国际区 App Store](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta**　首次启动显示演示数据。将手机和电脑接入同一可信局域网，在 Android 端打开**设置 → 连接 → 扫码添加电脑**，扫描桌面端的手机配对二维码。配对成功后自动切换到实时数据，支持会话、用量同步和桌面小组件。

### Agent HUD Remote

Remote 按运行智能体的电脑分配名额。iPhone 与 Apple Watch 可通过 Remote 阅读对话、发送消息、处理审批，并接收提醒和实时活动。具体操作取决于[客户端支持范围](#支持的-agent)。

<details>
<summary>分配名额与验证跨网络访问</summary>

1. 在 iPhone 应用内订阅，或在桌面端**设置 → 订阅**输入已有许可证。
2. 在**设置 → 远程**选择**为这台电脑使用名额**。Mac 可启用**优先使用 iCloud**。实时更新、文件传输或 iCloud 不可用时，设备也可通过 Agent HUD 中继连接。
3. 将 iPhone 切换至蜂窝网络，核对目标电脑的最近会话与状态更新时间。

</details>

## Continuity

**会话接管、交还与跨端审批**

桌面端、网页工作台和已授权的移动端可访问同一会话。以测试任务为例，收到工具调用请求后，可在移动端核对命令和工作目录，批准或拒绝执行。返回桌面端后，工作台时间线保留该会话的消息、工具请求与文件改动记录。

| 操作 | 条件与行为 |
| --- | --- |
| 自动接管 | 启用**设置 → 工作台 → 发消息时自动接管**后，用户发送消息时可接管空闲或休眠中的 Claude Code、Codex 会话。智能体互发消息不会触发接管。 |
| 继续会话 | 接管后保留原会话上下文，支持为下一轮选择模型和思考强度。 |
| 自动交还 | 达到配置的空闲时长后，Agent HUD 释放会话，并尝试在原桌面应用或终端重新打开。 |
| 取消投递 | 取消发送会停止后续投递。客户端已经接收的任务仍可能执行。 |

Claude 桌面端首次对话开始前，来自其他智能体的消息会排队至首轮结束。未送达的消息可在原会话中等待，也可转发到新会话。新会话不继承原对话历史。

<p align="center">
  <img src="docs/art/watch.zh-CN.png" alt="在 Apple Watch 上口述笔记，选择 Codex 发送任务，收到回复后切到 iPhone。" width="838"><br>
  <sub>在 Apple Watch 上口述新任务，交给 Mac 上的 Codex，再从 iPhone 继续对话</sub>
</p>

## Observability

**会话状态、额度与成本分析**

HUD 在屏幕边缘显示执行中、等待审批和已回复的会话。悬停面板显示各账户的额度、重置时间、余额与最近 24 小时的 Token 用量。支持交互的客户端可直接在 HUD 中处理工具请求和提问。

<p align="center">
  <img src="docs/videos/agent-hud-loop.zh-CN.webp" alt="灵动岛上的 Agent HUD 演示。光晕呼吸着红、黄、绿的额度色段；悬停后面板展开，显示 Claude 与 Codex 的额度、DeepSeek 的余额、过去 24 小时的 Token 与会话，点击后 Claude 的额度切换为消耗速率。随后 Claude 请求运行测试，用「批准一次」回应；它的回复以「有新回复」提醒出现，卡片上有「回到会话」" width="450"> <img src="docs/videos/simple-mode-tour.zh-CN.webp" alt="悬浮形态停靠在屏幕左侧的一段演示。五个 agent 图标外是额度圆环，随后显示百分比与余额。悬停在图标上，用一行写出该 agent 的额度；点击后展开 Claude 的卡片，显示额度、消耗速率与 24 小时的 Token 柱。接着用 Allow once 回应一个批准请求，展开一条 New reply 提醒及其 Return to session 按钮，最后把 HUD 拖到屏幕顶部再拖回" width="380"><br>
  <sub>MacBook 刘海形态 · 停在任意屏幕边缘的悬浮形态 · 示例数据</sub>
</p>

每个智能体的光晕以已用比例最高的额度窗口为准。默认配色下，已用比例达到 70% 时显示黄色，达到 90% 时显示红色。

### 用量统计

<p align="center">
  <img src="docs/art/statistics.zh-CN.png" alt="统计窗口里的一年：Token、按 API 标价值多少、订阅回本的倍数、一年里每一天的热力图、按模型堆叠的每日 Token，以及每个 agent 的占比。" width="838">
</p>

| 分析维度 | 指标 |
| --- | --- |
| 时间 | 当日、近 7 天、30 天、90 天或一年的用量趋势 |
| 智能体与模型 | Token 总量、用量占比及估算费用 |
| 会话与轮次 | 主会话及子智能体的 Token 用量、上下文占用、缓存命中情况 |
| 订阅 | 将订阅内用量按 API 标价折算，便于与订阅费用比较 |

费用为基于可用定价和用量记录的估算值。实际结算金额以服务商账单为准。

## Extensibility

**浏览器扩展、本地插件与事件订阅**

### 浏览器插件

Chrome 扩展通过 Native Messaging 将网页会话接入桌面端，支持会话同步、发送消息、新建对话、中断生成和定位原标签页。桌面端已内置原生消息宿主，无需单独安装 Node.js 桥接程序。

| 插件与源码 | 打开的网站 | Chrome 扩展 ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/)（含 Dot） | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>安装与连接验证</summary>

1. 在对应仓库选择 **Code → Download ZIP**，解压至固定目录。Chrome 加载后仍需保留该目录。
2. 打开 `chrome://extensions`，启用**开发者模式**，点击**加载已解压的扩展程序**，选择包含 `manifest.json` 的 `extension/` 目录。逐一核对扩展 ID。
3. 在 **Agent HUD → 设置 → 实验性 → 自定义智能体 → 智能体插件**中点击**刷新**，启用相应插件。
4. 登录目标网站并刷新对话页。在工作台选择该会话，验证能否定位到原标签页。若未检测到扩展，检查 Chrome 当前用户资料是否已启用对应扩展。

</details>

### 开发接口

| 接口 | 用途 | 参考 |
| --- | --- | --- |
| 智能体插件 | 上报会话与轮次状态，接收任务并返回结果。示例支持通过 `npm run mock` 离线验证双向通信。 | [Pi 示例](examples/pi-agent/README.md) |
| 事件订阅 | 在**设置 → 实验性 → 自定义插件**中选择事件，通过本地命令或 Webhook 接收通知。 | [事件协议与日志示例](https://agenthud.app/docs/zh/extensibility/event-subscriptions/) |
| HUD 工具 | 通过 MCP 调整面板布局、组件和用量视图。变更经用户预览并保存后生效。 | [MCP 文档](https://agenthud.app/docs/zh/mcp/) |

## 支持的 Agent

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD 支持的各个 agent 的标志排成一行。一道波浪从左到右掠过：每个标志醒来变成 Bot 开始工作，有几个带着感叹号跳起来请求批准，完成时露出笑脸，再变回标志" width="840">
  </picture>
</p>

Agent HUD 自动发现已安装的客户端。下表列出主要集成，完整矩阵包含其他客户端以及各自的功能限制。

| Agent | 额度 | 实时状态 | 批准 | 提问 | 回复 | 回到会话 | 互发消息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 需开启 | 需开启 | 需开启 | 应用 | 需开启 |
| **DeepSeek&nbsp;Harness** | 余额 | ✓ | ✓ | ✓ | ✓ | 窗口 | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity 的接入方式与权限说明</summary>

Agent HUD 提供两种接入方式，可在**设置 → 智能体 → Antigravity**中配置。

- **官方 CLI（推荐）**　通过 `agy` 新建会话、列出模型、刷新额度，并向 Agent HUD 托管的 CLI 会话发送消息。旧版 `agy` 可能[干扰正在运行的会话](https://github.com/google-antigravity/antigravity-cli/issues/1884)并产生额外用量。Agent HUD 使用独立目录隔离其启动的会话。[隔离测试](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165)
- **本地语言服务**　表中标为「需开启」的桌面端和 IDE 交互功能依赖此接口。[Google 支持人员](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)明确指出第三方应用不应调用该内部接口。使用前请查阅[服务条款](https://antigravity.google/terms)，违规操作可能导致账户访问受限。

两种方式均未开启时，仍可查看会话、Token、实时状态和 CLI 状态栏提供的额度。**回到会话**仅能打开应用或项目目录。Agent HUD 不读取 Antigravity 保存的登录信息。[相关讨论](https://github.com/jazzenchen/agent-hud-open/issues/214)

</details>

<details>
<summary>完整支持矩阵与各客户端的使用限制</summary>

| Agent | Token 与会话 | 额度 | 实时状态 | 批准 | 提问 | 回复 | 回到会话 | 轮次与调用 | 互发消息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 余额 | ✓ | ✓ | ✓ | ✓ | 窗口 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 需开启 | 需开启 | 需开启 | 应用 | ✓ | 需开启 |
| **Gemini&nbsp;Desktop** | 仅会话 | 手动 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 受限 |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | 项目 | 受限 | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | 会话 | ✓ | ✓ |  |  | ✓ |  |  | 受限 |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | 受限 |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | 受限 |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | 受限 |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**消息投递限制**

「受限」表示客户端通常在当前轮次结束时接收消息，无法在空闲时收件或由其他智能体新建会话。交互式 Qoder CLI 支持空闲时收件。OpenCode 2、Qoder CN 和 QoderWork 仅支持接收消息。

**客户端配置**

| 客户端 | 配置与限制 |
| --- | --- |
| Codex | Codex CLI 需要信任相应的回调才能处理审批。若客户端提示审核 Hooks，请核对当前安装路径。 |
| DeepSeek Harness | 在**设置 → 智能体 → DeepSeek**中安装插件后可处理审批与提问。macOS 和 Windows 上仅支持将现有窗口切到前台。 |
| Gemini Desktop | macOS 版按本地 ID 列出缓存会话，标题和正文已加密。有本地任务目录的会话标记为 Task。内置代码模式与 Antigravity 共用会话，用量仅计入 Antigravity。 |
| Kimi Code | 默认通过 [KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) 连接已运行的 Kimi Code 或 `kimi web`，支持空闲收件及新建会话。关闭 KAP 或客户端未运行时，消息在轮次结束时投递。Agent HUD 不会自行启动 Kimi Code。 |
| GitHub Copilot CLI | 审批和额度查询需在设置中分别启用。 |
| Cursor | Token 统计需要 3.27 或更高版本。云端会话可直接定位，本地会话仅支持打开项目文件夹。 |
| Grok Build | 在 macOS 上打开 Grok Build 后，可从 Agent HUD 新建文字会话或续聊。经典版 Agents Window 的侧栏可能不会列出新会话。 |
| Qoder、WorkBuddy、TRAE | 查询额度前，需在 Agent HUD 窗口中登录厂商网站。TRAE 需要启用全局 Hooks，仅提供会话数据。Qoder 使用自有密钥或设置 `QODER_EXPOSE_TOKEN_USAGE` 后才记录 Token 和逐轮明细。 |
| Factory Droid、Devin | Factory Droid 需要 Factory API Key 才能查询额度。Devin 从 CLI 本地缓存读取额度。 |
| Grok Bot | Cursor 服务端提供各 Bot 每日的 Token 数据。与 Cursor 使用同一账户时，从服务端读取周额度，否则读取 Bot 使用时更新的本地缓存。合并至 SuperGrok 的账户仅显示会话，共用的周额度在 Cursor 下显示。 |

Gemini Desktop 默认关闭**额度读取与 Task 授权提醒**。在**设置 → 智能体 → Gemini Desktop**中启用并授予辅助功能权限后，在英文版 Gemini 中打开 **Settings → Usage limits**，再回到 Agent HUD 刷新。Task 文件夹授权仍需在 Gemini 中处理。

终端窗格定位需要 iTerm2。表中 Qoder 包含 Qoder CN 与 QoderWork，TRAE 包含 TRAE CN，Devin 包含 CLI 与桌面端。另支持查询 GLM Coding Plan、OpenCode Go、MiniMax 和火山方舟的套餐额度。

</details>

## 社区

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X（@Jazzen_Chen）](https://x.com/Jazzen_Chen) · [贡献指南](CONTRIBUTING.md)

提交问题时请附上操作系统、Agent HUD 版本、客户端版本与复现步骤。请移除截图和日志中的密钥、配对码与私人对话内容。

### 微信群 · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Agent Hud 交流 02 微信群二维码" width="232"></p>

二维码在 2027 年 1 月 7 日前有效（北京时间）。如已过期或群已满，请使用 Discord。

[路线图](https://agenthud.app/docs/zh/help/coming-soon/) · [常见问题](https://agenthud.app/docs/zh/help/compare/) · [开发文档](https://agenthud.app/docs/zh/developers/architecture/) · [版本标签](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Star 历史

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
