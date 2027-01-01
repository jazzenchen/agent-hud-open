<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  在同一個工作台協調多個 AI 程式設計智慧體，跨裝置管理工作階段、核准請求與用量。
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#安裝"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#安裝"><img src="docs/badges/windows-linux.svg" alt="Windows 與 Linux 預覽版" height="22"></a>
  <a href="#行動裝置"><img src="docs/badges/ios-watch.svg" alt="iPhone 與 Apple Watch" height="22"></a>
  <a href="#行動裝置"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#瀏覽器擴充功能"><img src="docs/badges/chrome.svg" alt="Chrome 擴充功能" height="22"></a>
  <a href="https://agenthud.app/docs/zh/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust 與 Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0 授權條款" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.zh-CN.svg" alt="下載 Mac 版 Agent HUD" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.zh-CN.svg" alt="下載 Windows 版" width="162" height="36"></a>
  <a href="https://apps.apple.com/tw/app/agent-hud/id6812113619?uo=4"><img src="docs/buttons/app-store.svg" alt="從 App Store 取得 iPhone 與 Apple Watch App" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="下載已簽署的 Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/zh/developers/build-and-release/"><img src="docs/buttons/source.zh-CN.svg" alt="從原始碼建置 Agent HUD" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.zh-CN.png" alt="工作台左側按專案排列工作階段，中間是 Claude Code 申請執行結賬測試的核准卡片，右側時間軸顯示智慧體之間的訊息與回覆。" width="838"><br>
  <sub>桌面發行版的工作台 · 按專案選擇工作階段，核准工具呼叫，沿時間軸查看回覆 · 範例資料</sub>
</p>

<p align="center">
  <a href="#安裝">安裝</a> · <a href="#安裝-prompt">安裝 Prompt</a> · <a href="#支援的-agent">支援的 Agent</a> · <a href="https://agenthud.app">官方網站</a> · <a href="https://agenthud.app/docs/zh/">文件</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#社群">微信群</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>繁體中文</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## 安裝

將桌面版安裝在執行智慧體的電腦上。行動裝置透過配對存取桌面版提供的工作階段和用量資料。

| 平台 | 安裝檔 | 系統需求 |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple 晶片選 `arm64.dmg`，Intel 選 `x86_64.dmg` | macOS 14 及以上 |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 或 11，x64 |
| [Linux 預覽版](https://agenthud.app/linux) | `.deb` 或 `.AppImage` | x86_64，AppImage 可能需要 FUSE 2 |
| [iPhone 與 Apple Watch](https://apps.apple.com/tw/app/agent-hud/id6812113619) | App Store | 手錶需與 iPhone 配對 |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | 已簽署的 APK，手動更新 | Android 8.0 及以上 |

桌面版下載連結指向 GitHub Releases。在對應版本的 **Assets** 中選擇安裝檔，按同一版本的 `SHA256SUMS` 驗證檔案。Windows 和 Linux 安裝檔未經簽署。Android Beta 使用獨立的預發布頁。

### 指令列安裝

在 macOS 上可以使用 Homebrew 安裝。

```sh
brew install --cask jazzenchen/tap/agent-hud
```

已安裝 Node.js 20 或更高版本的系統可使用官方安裝器。安裝器自動選擇適用版本，可能包含測試版，並在安裝前驗證檔案。

```sh
npx @agenthud/install
```

在同一台電腦上保留一個安裝路徑。Agent HUD 啟動時會將用戶端回呼指向目前可執行檔案。

### 安裝 Prompt

將以下英文指令交給具有本機操作權限的編程智慧體。預設安裝桌面版和三個 Chrome 擴充功能，可視需要刪減擴充功能列表。

<details>
<summary><strong>Install and configure Agent HUD</strong> · 展開複製完整指令</summary>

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

[安裝與首次接入](https://agenthud.app/docs/zh/getting-started/install/) · [安裝器參數](src/apps/installer/README.md) · [從原始碼建置](https://agenthud.app/docs/zh/developers/build-and-release/)

**開放原始碼範圍**　[Apache-2.0](LICENSE) 授權涵蓋此儲存庫的本機引擎、桌面 HUD、MCP 伺服器及[區域網路通訊協定](https://agenthud.app/docs/zh/developers/local-network-protocol/)。桌面發行版另提供網頁工作台、電腦配對與 Agent HUD Remote。

## Communication

**智慧體間通信與任務委派**

Agent HUD 透過內建的 Model Context Protocol（MCP）服務連接不同用戶端的工作階段。發起方可以向已有工作階段傳送任務，也可以在目標用戶端允許的目錄中建立工作階段。接收方在自己的工作目錄和權限範圍內執行任務，並將回覆關聯到原訊息。

<details>
<summary>MCP 呼叫流程與投遞狀態</summary>

| 階段 | 工具 | 行為 |
| --- | --- | --- |
| 選擇裝置 | `list_devices` | 跨裝置呼叫時選擇目標，後續請求沿用同一 `device`。本機呼叫可省略。 |
| 定位專案 | `list_sessions` | 查詢可用工作階段和允許建立工作階段的目錄。 |
| 委派任務 | `send_message` / `start_session` | 分別用於已有工作階段和新工作階段，保留返回的訊息 ID。 |
| 關聯回覆 | `reply_message` | 接收方使用原訊息 ID 返回結果。 |
| 查詢結果 | `get_message` | 發起方查詢執行狀態並讀取回覆。 |

投遞、執行和回覆是獨立狀態。已送達的任務可能仍在排隊。查詢超時後，應先核對原訊息的狀態，避免重復執行。

**設定 → Agent → 智慧體互傳訊息**可設定回覆要求、執行中回合的訊息插入策略和新工作階段允許使用的目錄。

[訊息投遞與回執](https://agenthud.app/docs/zh/mcp/messaging/) · [MCP 使用指南](https://agenthud.app/docs/zh/mcp/messaging/)

</details>

## Connectivity

**裝置配對與遠端存取**

工作階段與專案檔案保留在執行智慧體的電腦上。遠端操作要求該電腦保持喚醒，且 Agent HUD 正在執行。連線方式決定網路要求和授權範圍。

| 存取方式 | 連線條件 | 授權範圍 |
| --- | --- | --- |
| 網頁工作台 | 區域網路或 Tailscale 直連 | 免費。瀏覽器需單獨授權 |
| 電腦間協作 | 區域網路或 Tailscale 直連 | 免費。配對後雙方可讀取工作階段和委派任務 |
| iPhone、Apple Watch | 與電腦處於同一網路 | 免費查看用量與工作階段概覽 |
| Android Beta | 與電腦處於同一可信區域網路 | 掃碼配對，同步用量和工作階段 |
| Agent HUD 中繼或 iCloud | 透過網際網路連接 | 執行智慧體的電腦需佔用 Remote 名額 |

區域網路與 Tailscale 直連需要開啟**設定 → 遠端 → 允許區域網路存取**。關閉此選項會停止直連與本機網頁服務，保留已有配對。iCloud 和中繼連接不受此開關影響。

<details>
<summary>授權網頁工作台</summary>

1. 在**設定 → 工作台 → 瀏覽器 → 連接其他瀏覽器**中選擇連線方式，點選**顯示連結**。
2. 在目標瀏覽器中開啟連結，或使用手機相機掃碼。
3. 核對瀏覽器與桌面版顯示的六位數字。確認一致後，在桌面版點選**允許**。

區域網路網頁使用 HTTP，僅限可信網路。使用網頁工作台無需安裝 Chrome 擴充功能。

</details>

### 配對兩台電腦

在一端的**設定 → 遠端**複製**Computer link**，五分鐘內在另一端貼上並連接。連結僅可使用一次，過期不會撤銷已建立的配對。僅配對受信任的電腦，可在**設定 → 遠端 → 裝置**中移除裝置。

### 行動裝置

<p align="center">
  <img src="docs/art/ios-sessions.zh-CN.png" alt="iPhone 工作階段列表" width="32%">
  <img src="docs/art/ios-conversation.zh-CN.png" alt="iPhone 工作階段詳情" width="32%">
  <img src="docs/art/ios-stats.zh-CN.png" alt="iPhone 用量統計" width="32%"><br>
  <sub>iPhone · 工作階段列表、對話與用量統計 · 示範資料</sub>
</p>

**iPhone 與 Apple Watch**　使用同一 Apple 帳號的 Mac 和 iPhone 可自動連線。手動配對時，在桌面版選擇**設定 → 遠端 → 連接手機 → 顯示 QR 碼**，使用 iPhone 端 Agent HUD 掃碼並在電腦上確認。Apple Watch 透過配對的 iPhone 接入。[中國大陸 App Store](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [台灣 App Store](https://apps.apple.com/tw/app/agent-hud/id6812113619)

**Android Beta**　首次啟動顯示示範資料。將手機和電腦接入同一可信區域網路，在 Android 端開啟**設定 → 連線 → 掃碼加入電腦**，掃描桌面版的手機配對 QR 碼。配對成功後自動切換到即時資料，支援工作階段、用量同步和桌面小工具。

### Agent HUD Remote

Remote 按執行智慧體的電腦分配名額。iPhone 與 Apple Watch 可透過 Remote 閱讀對話、傳送訊息、處理核准，並接收提醒和即時活動。具體操作取決於[用戶端支援範圍](#支援的-agent)。

<details>
<summary>分配名額與驗證跨網路存取</summary>

1. 在 iPhone 應用內訂閱，或在桌面版**設定 → 訂閱**輸入已有授權金鑰。
2. 在**設定 → 遠端**選擇**為這台電腦使用名額**。Mac 可啟用**優先使用 iCloud**。即時更新、檔案傳輸或 iCloud 不可用時，裝置也可透過 Agent HUD 中繼連接。
3. 將 iPhone 切換至行動網路，核對目標電腦的最近工作階段與狀態更新時間。

</details>

## Continuity

**工作階段接管、交還與跨端核准**

桌面版、網頁工作台和已授權的行動裝置可存取同一工作階段。以測試任務為例，收到工具呼叫請求後，可在行動裝置核對指令和工作目錄，核准或拒絕執行。返回桌面版後，工作台時間軸保留該工作階段的訊息、工具請求與檔案改動記錄。

| 操作 | 條件與行為 |
| --- | --- |
| 自動接管 | 啟用**設定 → 工作台 → 傳送訊息時自動接管**後，使用者傳送訊息時可接管空閒或休眠中的 Claude Code、Codex 工作階段。智慧體互傳訊息不會觸發接管。 |
| 繼續工作階段 | 接管後保留原工作階段上下文，支援為下一輪選擇模型和思考強度。 |
| 自動交還 | 達到設定的空閒時長後，Agent HUD 釋放工作階段，並嘗試在原桌面應用或終端機重新開啟。 |
| 取消投遞 | 取消傳送會停止後續投遞。用戶端已經接收的任務仍可能執行。 |

Claude 桌面版首次對話開始前，來自其他智慧體的訊息會排隊至首輪結束。未送達的訊息可在原工作階段中等待，也可轉發到新工作階段。新工作階段不繼承原對話記錄。

<p align="center">
  <img src="docs/art/watch.zh-CN.png" alt="在 Apple Watch 上口述筆記，選擇 Codex 傳送任務，收到回覆後切到 iPhone。" width="838"><br>
  <sub>在 Apple Watch 上口述新任務，交給 Mac 上的 Codex，再從 iPhone 繼續對話</sub>
</p>

## Observability

**工作階段狀態、額度與成本分析**

HUD 在螢幕邊緣顯示執行中、等待核准和已回覆的工作階段。游標停留時面板顯示各帳號的額度、重設時間、餘額與最近 24 小時的 Token 用量。支援互動的用戶端可直接在 HUD 中處理工具請求和提問。

<p align="center">
  <img src="docs/videos/agent-hud-loop.zh-CN.webp" alt="靈動島上的 Agent HUD 演示。光暈呼吸著紅、黃、綠的額度色段；游標停留時後面板展開，顯示 Claude 與 Codex 的額度、DeepSeek 的餘額、過去 24 小時的 Token 與工作階段，點選後 Claude 的額度切換為消耗速率。隨後 Claude 請求執行測試，用「核准一次」回應；它的回覆以「有新回覆」提醒出現，卡片上有「回到工作階段」" width="450"> <img src="docs/videos/simple-mode-tour.zh-CN.webp" alt="懸浮模式停靠在螢幕左側的一段演示。五個 agent 圖標外是額度圓環，隨後顯示百分比與餘額。游標停留時在圖標上，用一行寫出該 agent 的額度；點選後展開 Claude 的卡片，顯示額度、消耗速率與 24 小時的 Token 柱。接著用 Allow once 回應一個核准請求，展開一條 New reply 提醒及其 Return to session 按鈕，最後把 HUD 拖到螢幕頂部再拖回" width="380"><br>
  <sub>MacBook 瀏海模式 · 停在任意螢幕邊緣的懸浮模式 · 範例資料</sub>
</p>

每個智慧體的光暈以已用比例最高的額度視窗為準。預設配色下，已用比例達到 70% 時顯示黃色，達到 90% 時顯示紅色。

### 用量統計

<p align="center">
  <img src="docs/art/statistics.zh-CN.png" alt="統計視窗裡的一年：Token、按 API 標價值多少、訂閱回本的倍數、一年里每一天的熱力圖、按模型堆疊的每日 Token，以及每個 agent 的佔比。" width="838">
</p>

| 分析維度 | 指標 |
| --- | --- |
| 時間 | 當日、近 7 天、30 天、90 天或一年的用量趨勢 |
| 智慧體與模型 | Token 總量、用量佔比及估算費用 |
| 工作階段與回合 | 主工作階段及子智慧體的 Token 用量、上下文佔用、快取命中情況 |
| 訂閱 | 將訂閱內用量按 API 標價折算，便於與訂閱費用比較 |

費用為基於可用定價和用量記錄的估算值。實際結算金額以服務供應商帳單為準。

## Extensibility

**瀏覽器擴充功能、本機外掛與事件訂閱**

### 瀏覽器擴充功能

Chrome 擴充功能透過 Native Messaging 將網頁工作階段接入桌面版，支援工作階段同步、傳送訊息、建立對話、中斷生成和定位原分頁。桌面版已內建原生訊息主機，無需單獨安裝 Node.js 橋接程式。

| 外掛與原始碼 | 開啟的網站 | Chrome 擴充功能 ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/)（含 Dot） | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>安裝與連線驗證</summary>

1. 在對應儲存庫選擇 **Code → Download ZIP**，解壓縮至固定目錄。Chrome 載入後仍需保留該目錄。
2. 開啟 `chrome://extensions`，啟用**開發者模式**，點選**載入已解壓縮的擴充功能**，選擇包含 `manifest.json` 的 `extension/` 目錄。逐一核對擴充功能 ID。
3. 在 **Agent HUD → 設定 → 實驗性 → 自訂智慧體 → Agent plugins**中點選**重新整理**，啟用相應外掛。
4. 登入目標網站並重新整理對話頁。在工作台選擇該工作階段，驗證能否定位到原分頁。若未偵測到擴充功能，檢查 Chrome 目前使用者資料是否已啟用對應擴充功能。

</details>

### 開發介面

| 介面 | 用途 | 參考 |
| --- | --- | --- |
| 智慧體外掛 | 上報工作階段與回合狀態，接收任務並返回結果。範例支援透過 `npm run mock` 離線驗證雙向通信。 | [Pi 範例](examples/pi-agent/README.md) |
| 事件訂閱 | 在**設定 → 實驗性 → 自訂外掛**中選擇事件，透過本機指令或 Webhook 接收通知。 | [事件通訊協定與記錄檔範例](https://agenthud.app/docs/zh/extensibility/event-subscriptions/) |
| HUD 工具 | 透過 MCP 調整面板佈局、元件和用量視圖。變更經使用者預覽並保存後生效。 | [MCP 文件](https://agenthud.app/docs/zh/mcp/) |

## 支援的 Agent

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD 支援的各個 agent 的標誌排成一行。一道波浪從左到右掠過：每個標誌醒來變成 Bot 開始工作，有幾個帶著感嘆號跳起來請求核准，完成時露出笑臉，再變回標誌" width="840">
  </picture>
</p>

Agent HUD 自動發現已安裝的用戶端。下表列出主要集成，完整矩陣包含其他用戶端以及各自的功能限制。

| Agent | 額度 | 即時狀態 | 核准 | 提問 | 回覆 | 回到工作階段 | 互發訊息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 需開啟 | 需開啟 | 需開啟 | 應用 | 需開啟 |
| **DeepSeek&nbsp;Harness** | 餘額 | ✓ | ✓ | ✓ | ✓ | 視窗 | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity 的接入方式與權限說明</summary>

Agent HUD 提供兩種接入方式，可在**設定 → Agent → Antigravity**中設定。

- **官方 CLI（推薦）**　透過 `agy` 建立工作階段、列出模型、重新整理額度，並向 Agent HUD 托管的 CLI 工作階段傳送訊息。舊版 `agy` 可能[干擾正在執行的工作階段](https://github.com/google-antigravity/antigravity-cli/issues/1884)並產生額外用量。Agent HUD 使用獨立目錄隔離其啟動的工作階段。[隔離測試](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165)
- **本機語言服務**　表中標為「需開啟」的桌面版和 IDE 互動功能依賴此介面。[Google 支援人員](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)明確指出第三方應用不應呼叫該內部介面。使用前請查閱[服務條款](https://antigravity.google/terms)，違規操作可能導致帳號存取受限。

兩種方式均未開啟時，仍可查看工作階段、Token、即時狀態和 CLI 狀態列提供的額度。**回到工作階段**僅能開啟應用或專案目錄。Agent HUD 不讀取 Antigravity 保存的登入資訊。[相關討論](https://github.com/jazzenchen/agent-hud-open/issues/214)

</details>

<details>
<summary>完整支援矩陣與各用戶端的使用限制</summary>

| Agent | Token 與工作階段 | 額度 | 即時狀態 | 核准 | 提問 | 回覆 | 回到工作階段 | 回合與呼叫 | 互發訊息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 餘額 | ✓ | ✓ | ✓ | ✓ | 視窗 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 需開啟 | 需開啟 | 需開啟 | 應用 | ✓ | 需開啟 |
| **Gemini&nbsp;Desktop** | 僅工作階段 | 手動 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 受限 |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | 專案 | 受限 | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | 工作階段 | ✓ | ✓ |  |  | ✓ |  |  | 受限 |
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

**訊息投遞限制**

「受限」表示用戶端通常在目前回合結束時接收訊息，無法在空閒時收件或由其他智慧體建立工作階段。互動式 Qoder CLI 支援空閒時收件。OpenCode 2、Qoder CN 和 QoderWork 僅支援接收訊息。

**用戶端設定**

| 用戶端 | 設定與限制 |
| --- | --- |
| Codex | Codex CLI 需要信任相應的回呼才能處理核准。若用戶端提示審核 Hooks，請核對目前安裝路徑。 |
| DeepSeek Harness | 在**設定 → Agent → DeepSeek**中安裝外掛後可處理核准與提問。macOS 和 Windows 上僅支援將現有視窗切到前台。 |
| Gemini Desktop | macOS 版按本機 ID 列出快取工作階段，標題和正文已加密。有本機任務目錄的工作階段標記為 Task。內建程式碼模式與 Antigravity 共用工作階段，用量僅計入 Antigravity。 |
| Kimi Code | 預設透過 [KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) 連接已執行的 Kimi Code 或 `kimi web`，支援空閒收件及建立工作階段。關閉 KAP 或用戶端未執行時，訊息在回合結束時投遞。Agent HUD 不會自行啟動 Kimi Code。 |
| GitHub Copilot CLI | 核准和額度查詢需在設定中分別啟用。 |
| Cursor | Token 統計需要 3.27 或更高版本。雲端工作階段可直接定位，本機工作階段僅支援開啟專案資料夾。 |
| Grok Build | 在 macOS 上開啟 Grok Build 後，即可從 Agent HUD 建立或繼續文字對話。傳統版 Agents Window 的側邊欄可能不會列出新對話。 |
| Qoder、WorkBuddy、TRAE | 查詢額度前，需在 Agent HUD 視窗中登入廠商網站。TRAE 需要啟用全局 Hooks，僅提供工作階段資料。Qoder 使用自有金鑰或設定 `QODER_EXPOSE_TOKEN_USAGE` 後才記錄 Token 和逐輪明細。 |
| Factory Droid、Devin | Factory Droid 需要 Factory API Key 才能查詢額度。Devin 從 CLI 本機快取讀取額度。 |
| Grok Bot | Cursor 服務端提供各 Bot 每日的 Token 資料。與 Cursor 使用同一帳號時，從服務端讀取每週額度，否則讀取 Bot 使用時更新的本機快取。合併至 SuperGrok 的帳號僅顯示工作階段，共用的每週額度在 Cursor 下顯示。 |

Gemini Desktop 預設關閉**額度讀取與 Task 授權提醒**。在**設定 → Agent → Gemini Desktop**中啟用並授予輔助功能權限後，在英文版 Gemini 中開啟 **Settings → Usage limits**，再回到 Agent HUD 重新整理。Task 資料夾授權仍需在 Gemini 中處理。

終端機窗格定位需要 iTerm2。表中 Qoder 包含 Qoder CN 與 QoderWork，TRAE 包含 TRAE CN，Devin 包含 CLI 與桌面版。另支援查詢 GLM Coding Plan、OpenCode Go、MiniMax 和火山方舟的套餐額度。

</details>

## 社群

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X（@Jazzen_Chen）](https://x.com/Jazzen_Chen) · [貢獻指南](CONTRIBUTING.md)

提交問題時請附上作業系統、Agent HUD 版本、用戶端版本與重現步驟。請移除截圖和記錄檔中的金鑰、配對碼與私人對話內容。

### 微信群 · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Agent Hud 交流 02 微信群 QR 碼" width="232"></p>

此 QR 碼在 2027 年 1 月 7 日前有效（北京時間）。若已過期或群組已滿，請改用 Discord。

[路線圖](https://agenthud.app/docs/zh/help/coming-soon/) · [常見問題](https://agenthud.app/docs/zh/help/compare/) · [開發文件](https://agenthud.app/docs/zh/developers/architecture/) · [版本標籤](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Star 歷史

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
