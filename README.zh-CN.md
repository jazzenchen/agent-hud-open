<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>AI agents 的统一工作台。</strong><br>
  在屏幕上，在手机上，在手腕上。
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.zh-CN.svg" alt="下载 Mac 版 Agent HUD" width="180" height="36"></a>
  <a href="https://apps.apple.com/cn/app/agent-hud/id6812113619?uo=4"><img src="docs/buttons/app-store.svg" alt="从 App Store 获取 iPhone 与 Apple Watch App" width="138" height="36"></a>
  <a href="docs/build-from-source.zh-CN.md"><img src="docs/buttons/source.zh-CN.svg" alt="从源码构建 Agent HUD" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">官网</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#社区">微信群</a> · <a href="#支持的-agent">支持的 agent</a> · <a href="docs/README.md">文档</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.zh-CN.png" alt="浏览器窗口里的 Agent HUD 页面，地址是这台电脑自己。左边是电脑上的会话，按项目分组，每条前面是各自 agent 的标志，由另一个会话发起的会话列在它下面，其中两条标着「1 个请求」。中间是一段 Claude Code 的对话，有一张请求运行结账测试的卡片，带「拒绝」与「允许」；回复框下方可以选模型、思考程度和权限。右边是「时间线」：会话的各轮在一条线上，与其他 agent 的往来消息从线上分出去，叠在一起的分支显示为 +2。左下角是各个 agent 的额度或余额。" width="838"><br>
  <sub>所有 agent 的会话在同一页，由你自己的电脑提供 · 示例数据</sub>
</p>

Agent 在你的电脑上工作，Agent HUD 把它们放到同一处：看谁在忙、谁在等你，接上一段对话，给出下一个决定。在电脑前，也在离开电脑之后。

## 安装

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac，用 Homebrew
npx @agenthud/install                            # Mac、Windows 或 Linux，用 Node.js
```

也可以直接下载[发行版](https://agenthud.app/mac)。如果 Agent HUD 对你有用，点个 Star，能让更多人找到它。

## 一个工作台，任何浏览器都能打开

**所有会话，都在一处。** 上面这个页面由[发行版](https://agenthud.app/mac)在你自己的电脑上提供。在这台电脑上打开，或者在同一网络里的手机、平板和另一台电脑上打开。

- **看谁在等你**：每一个会话，按项目分组，带着各自 agent 的标志。
- **当场批准**：允许或拒绝一次工具调用，回答提问，回一句话，或者开一个新会话。
- **跟着进度**：计划做到第几步，以及 agent 在每个文件里改了什么。

## 在屏幕上

**你的 agents，一目了然。** 屏幕边缘告诉你：谁还在忙，谁已经完成，谁正在等你。

<p align="center">
  <img src="docs/videos/agent-hud-loop.zh-CN.webp" alt="灵动岛上的 Agent HUD 演示。光晕呼吸着红、黄、绿的额度色段；悬停后面板展开，显示 Claude 与 Codex 的额度、DeepSeek 的余额、过去 24 小时的 Token 与会话，点击后 Claude 的额度切换为消耗速率。随后 Claude 请求运行测试，用「批准一次」回应；它的回复以「有新回复」提醒出现，卡片上有「回到会话」" width="450"> <img src="docs/videos/simple-mode-tour.zh-CN.webp" alt="简约形态停靠在屏幕左侧的一段演示。五个 agent 图标外是额度圆环，随后显示百分比与余额。悬停在图标上，用一行写出该 agent 的额度；点击后展开 Claude 的卡片，显示额度、消耗速率与 24 小时的 Token 柱。接着用 Allow once 回应一个批准请求，展开一条 New reply 提醒及其 Return to session 按钮，最后把 HUD 拖到屏幕顶部再拖回" width="380"><br>
  <sub>MacBook 刘海处的刘海形态 · 停在任意屏幕边缘的简约形态 · 示例数据</sub>
</p>

- **光晕**：每个 agent 一种颜色，按它用量最高的那项额度。绿色，已用达到 70% 为黄色，达到 90% 为红色。
- **悬停**：额度及其重置时间、余额、过去 24 小时的 Token，以及会话。
- **请求**：直接在 HUD 上批准、拒绝或回答，再一键回到那个会话。

## 在手机上

**需要做决定时，不必停下脚步。** 在 iPhone 上查看进展、阅读回复、继续对话。agent 遇到只有你能决定的事，就在手机上回答。

<p align="center">
  <img src="docs/art/phone.zh-CN.png" alt="iPhone 上的 Agent HUD。首页：Claude 的每周额度和一条等待批准的请求。会话页：今天的 Token，会话按项目分组，由另一个会话发起的会话列在它下面。单个会话的页面，有「对话」「时间线」「任务」「改动」等标签，对话里是那条请求。" width="838">
</p>

## 在手腕上

**从手腕开始，在 iPhone 上继续。** 抬腕说出一个想法，它就成为家中 Mac 上的一个会话。回复会回到你的手表上。

<p align="center">
  <img src="docs/art/watch.zh-CN.png" alt="Apple Watch 的四个画面：正在录一条新笔记；笔记的文字与「发给 agent」按钮；发给 Claude 或 Codex；笔记标着 Codex 已回复。" width="838"><br>
  <sub>对 Apple Watch 说出的一条笔记，成为 Mac 上的一个 Codex 会话 · 离开家后，手机与手表需要 <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## 让 agents 彼此对话

**继续已有对话。** Agent HUD 接管支持的 Claude Code 或 Codex 会话后，你可以为下一轮选择模型和思考强度。归还时，Agent HUD 会尝试用原来的客户端重新打开会话。如果 Claude 桌面端还在等你发第一条消息，其他智能体发来的消息会排队，等你的第一轮对话结束后再投递。

**处理没送到的消息。** 你可以在原会话排队等待、查看会话，或把消息发到不带原对话历史的新会话。选择「取消发送」会停止 Agent HUD 后续投递，客户端已经接收的消息仍可能执行。

**你的 agents 也在用 Agent HUD。** 通过内置的 MCP 服务，Claude Code 可以请一个 Codex 会话审一遍改动并拿回答复，也可以新开一个会话，把任务交给它。

- **只传消息，不交出会话**：过去的只有 agent 写下的那条消息。项目本身就是它们共同的上下文。
- **打造你自己的界面**：告诉 agent 你想让 HUD 是什么样子，看预览，满意后按**保存**。

[如何让 agents 互发消息](https://agenthud.app/docs/zh/mcp/messaging/)

## 支持的 agent

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD 支持的各个 agent 的标志排成一行。一道波浪从左到右掠过：每个标志醒来变成 Bot 开始工作，有几个带着感叹号跳起来请求批准，完成时露出笑脸，再变回标志" width="840">
  </picture>
</p>

安装并登录想要关注的 agent，Agent HUD 会自动发现它们。下面四款功能齐全：

| Agent | 额度 | 实时状态 | 批准 | 提问 | 回复 | 回到会话 | 互发消息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 需开启 | 需开启 | 需开启 | 应用 | 需开启 |
| **DeepSeek&nbsp;Harness** | 余额 | ✓ | ✓ | ✓ | ✓ | 窗口 | ✓ |

**已知问题：Antigravity。** 上表中标为「需开启」的功能默认关闭。Agent HUD 有两种方式可以与 Antigravity 配合，需要你在「设置 → 智能体 → Antigravity → 连接方式」中手动开启其中一种。开启前会说明风险，由你决定是否使用。

- **Antigravity 的命令行工具 `agy`（推荐）。** [Google 的条款](https://antigravity.google/terms)允许这种方式。你可以新建会话、列出模型、刷新额度，也可以给 Agent HUD 托管的 CLI 会话继续发消息。与 Antigravity 桌面端或 IDE 交互必须开启语言服务（Language Server），即使会话空闲也一样。`agy` 有一个已知问题：从 1.5.17 起，新启动的 `agy` 可能会接管另一个 `agy` 正在运行的对话（[antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)），干扰正在进行的工作并消耗额度，有时消耗很多。我们在 1.5.18 和 1.5.21 上复现了这个问题，没有找到从外部预防的办法，因此建议只在没有其他 Antigravity CLI 会话运行时使用。
- **Antigravity 的本地 language server。** 支持上表中所有「需开启」的功能，包括桌面 App 中的对话。Google 支持人员表示，第三方应用[绝不应调用这个内部接口](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)；Google 的条款只允许使用受支持的接口，并说明违反条款可能会被暂停 Antigravity 的使用权限，可以申诉。我们推荐改用 `agy`。

无论开启哪种方式或都不开启，「回到会话」都只能打开 Antigravity 或会话所在的文件夹，不能定位到具体对话；Agent HUD 也不会读取 Antigravity 保存的登录信息。两种方式都不开启时，会话、Token、实时状态以及来自 CLI 状态栏的额度仍可使用；Windows 上装不了状态栏，需要开启其中一种方式才能看到额度。详情见[我们向 Google 提的问题](https://github.com/google-antigravity/antigravity-cli/issues/2053)和 [#214](https://github.com/jazzenchen/agent-hud-open/issues/214)。

<details>
<summary><strong>其余 25 款 agent，以及每一款支持什么</strong></summary>

| Agent | Token 与会话 | 额度 | 实时状态 | 批准 | 提问 | 回复 | 回到会话 | 轮次与调用 | 互发消息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 余额 | ✓ | ✓ | ✓ | ✓ | 窗口 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 需开启 | 需开启 | 需开启 | 应用 | ✓ | 需开启 |
| **Gemini&nbsp;Desktop** | 仅会话 | 手动 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 受限 |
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

macOS 上的 **Gemini Desktop** 按本地 ID 列出缓存的会话，可一键回到原对话。有本地任务目录的会话会标为 Task。Gemini 加密了标题和正文。「额度读取与 Task 授权提醒」默认关闭。在 Agent HUD 的「设置 → 智能体 → Gemini Desktop」中开启后，按提示授予辅助功能权限。读取额度时，在英文版 Gemini 打开 **Settings → Usage limits**，再在 Agent HUD 刷新。内置代码模式与 Antigravity 共用会话，用量只在 Antigravity 下统计一次。开启辅助功能后，HUD 也会提醒当前 Gemini 窗口中显示的 Task 文件夹授权请求。请在 Gemini 内批准或取消。

互发消息标着**受限**的，消息只在这一轮结束时送到：空闲的会话收不到，要等你在那里再发起一轮。

**Kimi**：只要 Kimi Code 应用或 `kimi web` 开着，空闲的 Kimi Code 会话会立即收到消息，其他 agent 也能新开 Kimi Code 会话。这项默认开启；不想要的话，在设置 → 智能体 → Kimi Code 中关闭 Kimi Code 的 KAP 服务。Agent HUD 用的是 [Kimi 为其他 agent 提供的 KAP 协议](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)，不会自己启动 Kimi Code。关闭后或 Kimi Code 没打开时，消息仍在会话的一轮结束时送到。

另外还读取 **GLM Coding Plan**、**OpenCode Go**、**MiniMax** 与 **火山方舟** 的套餐额度。Qoder 包括 Qoder CN 与 QoderWork，TRAE 包括 TRAE CN，Devin 包括 CLI 与 Devin Desktop。Codex CLI 的批准需先在 Codex 中信任回调（Codex 桌面版不需要），DeepSeek Harness 的批准和提问需先安装 Agent HUD 插件（设置 → 智能体 → DeepSeek），Copilot 的批准与额度分别在设置中打开。Qoder、WorkBuddy 与 TRAE 的额度需先在 Agent HUD 自己的窗口里登录厂商网站。TRAE 不提供 Token，只显示会话；打开它的全局 Hooks 后才会运行 Agent HUD 的回调。Qoder 只在使用你自己密钥的模型、或设置了 `QODER_EXPOSE_TOKEN_USAGE` 时记录 Token，逐轮明细也随之才有。一键回到终端窗格需要 iTerm2；Cursor 能回到云端 agent 的对话，本地对话只能打开它的文件夹。DeepSeek Harness 的一键回到只把桌面版的窗口带到前面（macOS 与 Windows），还回不到具体会话；Windows 上的链接已带上会话，等 Harness 支持后就能直接打开。[互发消息](https://agenthud.app/docs/zh/mcp/messaging/)标为「受限」的 agent 只在自己的一轮结束时收消息，空闲时收不到，也不能被新开会话；只有交互式的 Qoder CLI 会话空闲时也收得到。OpenCode 2、Qoder CN 与 QoderWork 只收不发。Factory Droid 的额度需要 Factory API Key，Devin 的额度来自其 CLI 的本机缓存。Cursor 的 Token 需要 Cursor 3.27 或更新版本。Grok Bot 的 Bot 运行在 Cursor 的服务器上，由服务器给出每个 Bot 每天的 Token；已合并到 SuperGrok 的账户没有这项数据，只显示会话。Cursor 与 Grok Bot 登录同一账户时，Grok Bot 的周额度也从这些服务器读取；否则读取 Bot 自己的缓存，而 Bot 只在使用时刷新它。已合并到 SuperGrok 的账户由 Cursor 和 Grok Bot 共用一个周额度，Cursor 一栏按 Cursor 自己的显示读取它。

</details>

## 看清 Token 用量

**额度告诉你还剩多少，Token 用量让你看懂它是怎么花掉的**：哪些 agent、模型和会话，以及随时间怎样变化。

<p align="center">
  <img src="docs/art/statistics.zh-CN.png" alt="统计窗口里的一年：Token、按 API 标价值多少、订阅回本的倍数、一年里每一天的热力图、按模型堆叠的每日 Token，以及每个 agent 的占比。" width="838">
</p>

| 维度 | 可以追踪 |
| --- | --- |
| **时间** | 今天、近 7 天、30 天、90 天或一年。每个 Token 都留在你的电脑上。 |
| **Agent&nbsp;与模型** | 每个 agent 的占比、Token 与费用，以及用到的模型。 |
| **会话与轮次** | 会话的 Token（含子 agent 的部分）、上下文占用与缓存命中。 |
| **费用与订阅** | 按标价估算的费用，以及每个订阅的用量按 API 标价值多少。 |

## 占用小

**HUD 需要长时间运行，轻量常驻本身就是产品体验。** 下面是在真实 Mac 上闲时测到的数字：

<!-- 数字来自按 docs/performance.md 测量的发布构建。 -->
<table>
  <tr>
    <td align="center" width="33%"><h3>约 7%</h3>单核 CPU</td>
    <td align="center" width="33%"><h3>约 240 MB</h3>内存</td>
    <td align="center" width="33%"><h3>约 0.1 Wh</h3>8 小时的能耗</td>
  </tr>
</table>

基于 Tauri 2 构建：Rust 核心、React 界面，每个操作系统各有一层很薄的原生代码。macOS 与 Windows 已可用，Linux 处于预览。[测量方法](docs/performance.md#measured-footprint)

## Agent HUD Remote

**走到哪里，agents 都在身边。** 在同一个网络里，标 ✓ 的都免费。Remote 经由你自己的 iCloud 把它们带到任何网络，再加上标 ★ 的。

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| 额度、余额、Token 统计与会话 | ✓ | ✓ |
| 对话，以及给 agents 发消息 | ★ | ★ |
| 工具调用、提问与计划 | ★ | ★ |
| 说出的一条笔记变成新会话 | ★ | ★ |
| 提醒与实时活动 | ★ | ★ |

<sub>✓ 免费使用 · ★ 需要订阅</sub>

**在 App Store 订阅**，在 iPhone App 里完成：[中国区](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [国际区](https://apps.apple.com/us/app/agent-hud/id6812113619)

## 保护你的数据

- **在你的电脑上读取**：agent 本来就在保存的记录。用量历史留在本地数据库里。
- **从各家读取**：额度与余额，用 agent 已有的登录。任何一次读取都不会给模型发消息。
- **上传**：从本仓库源码构建的版本不上传任何东西。

发行版发给 iPhone 与 Apple Watch 的内容，以及怎样加密：[你的数据](docs/data.zh-CN.md)。

## 社区

有问题、想法或 bug，欢迎到 [Discord](https://discord.gg/cpTPDgWwXR)、[X（@Jazzen_Chen）](https://x.com/Jazzen_Chen)、微信群或 [issues](https://github.com/jazzenchen/agent-hud-open/issues) 找我。

用微信扫码加入「Agent Hud 交流 02」。

<p><img src="docs/art/wechat-group.png" alt="Agent Hud 交流 02 微信群二维码" width="220"></p>

群码有效至 2026 年 12 月 31 日（北京时间）。如果群码过期或群已满，可以到 Discord 找我。

## 更多

[即将推出](docs/roadmap.zh-CN.md) · [常见问题](docs/common-questions.zh-CN.md) · [从源码构建](docs/build-from-source.zh-CN.md) · [文档](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [微信群](#社区) · [Apache-2.0](LICENSE)

## Star 历史

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
