<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>AI Agent 的統一工作台。</strong><br>
  在螢幕上，在手機上，在手腕上。
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="下載 Mac 版 Agent HUD" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store：iPhone 與 Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="從原始碼建置 Agent HUD" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">官網</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#社群">微信群</a> · <a href="#支援的-agent">支援的 Agent</a> · <a href="docs/README.md">文件</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>繁體中文</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="瀏覽器視窗中的 Agent HUD 頁面，網址為這台電腦本身的位址。左側為電腦上的工作階段，依專案分組，每筆前方帶有各自 Agent 的標誌，由另一個工作階段發起的項目列在其下方，其中兩筆標示為 1 waiting。中間為一段 Claude Code 對話，內含執行結帳測試的請求卡片以及 Deny 與 Allow 按鈕，回覆框下方可選擇模型、思考程度與權限。右側為 Timeline 分頁：工作階段的各輪對話排成一條線，與其他 Agent 的往來訊息從線上分岔而出，折疊的分支顯示為 +2。左下角為各個 Agent 的額度或餘額。" width="838"><br>
  <sub>所有 Agent 的工作階段集中於同一頁面，由你自己的電腦提供服務 · 範例資料</sub>
</p>

你的 Agent 在你的電腦上工作，Agent HUD 將它們匯聚一處：一眼看清誰正在忙碌、誰在等你，接續一段對話，做出下一個決定。無論是在書桌前，還是離開座位之後。

## 安裝

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac，使用 Homebrew
npx @agenthud/install                            # Mac、Windows 或 Linux，使用 Node.js
```

或直接下載[發行版](https://agenthud.app/mac)。如果 Agent HUD 對你有幫助，點個 Star 能讓更多人發現它。

## 一個工作台，任何瀏覽器都能開啟

**所有工作階段，集中一處。** [發行版](https://agenthud.app/mac)會從你自己的電腦提供上述頁面。你可以在這台電腦上開啟，也可以在同一網路下的手機、平板或另一台電腦上開啟。

- **看清誰在等你**：每個工作階段依專案分組，並帶有各自 Agent 的標誌。
- **即時核准**：當場允許或拒絕工具呼叫、回答提問、回覆訊息，或開啟新的工作階段。
- **掌握進度**：隨時追蹤計畫推進到哪一步，以及 Agent 在每個檔案中所做的變更。

## 在螢幕上

**你的 Agent，一目了然。** 螢幕邊緣即時告訴你：誰還在忙碌、誰已完成，以及誰正等著你。

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="MacBook 瀏海處的 Agent HUD 示範。光暈以紅、黃、綠的額度區段呼吸閃動；游標懸停後面板展開，顯示 Claude 與 Codex 的額度、DeepSeek 的餘額、過去 24 小時的 Token 與工作階段，點擊後 Claude 的額度切換為消耗速率。接著 Claude 請求執行測試套件並以 Allow once 回應，其回覆以 New reply 提醒出現，卡片上提供 Return to session 按鈕" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="簡約模式停靠在螢幕左側的示範。五個 Agent 圖示外圍顯示額度圓環，隨後顯示百分比與餘額。游標懸停在圖示上時，會以單行顯示該 Agent 的額度；點擊後展開 Claude 的卡片，顯示額度、消耗速率與 24 小時 Token 長條圖。接著以 Allow once 回應一則權限請求，展開一則帶有 Return to session 的 New reply 提醒，最後將 HUD 拖曳至螢幕頂端再拖回" width="380"><br>
  <sub>MacBook 瀏海處的瀏海模式 · 停靠於任意螢幕邊緣的簡約模式 · 範例資料</sub>
</p>

- **光暈**：每個 Agent 各一種顏色，依據其使用率最高的額度變化。綠色為正常，已用達 70% 轉黃，達 90% 轉紅。
- **懸停**：檢視額度與重置時間、餘額、過去 24 小時的 Token 用量以及工作階段。
- **請求**：直接在 HUD 上核准、拒絕或回答，再一鍵跳回該工作階段。

## 在手機上

**需要做決定時，不必停下腳步。** 在 iPhone 上查看進度、閱讀回覆並繼續對話。當 Agent 遇到只有你能決定的事項，就在手機上直接回應。

<p align="center">
  <img src="docs/art/phone.png" alt="iPhone 上的 Agent HUD。首頁：Claude 的每週額度與一則等待核准的請求。工作階段頁：今日 Token 用量與依專案分組的工作階段，由另一個工作階段發起的項目列在其下方。單一工作階段頁面包含 Conversation、Timeline、Tasks 與 Changes 分頁，對話中顯示該筆請求。" width="838">
</p>

## 在手腕上

**從手腕開始，在 iPhone 上接續。** 抬起手腕說出一個想法，它就會成為家中 Mac 上的一個工作階段。回覆會直接回到你的手錶上。

<p align="center">
  <img src="docs/art/watch.png" alt="Apple Watch 的四個畫面：錄製一則新語音筆記；筆記文字與 Send to an agent 按鈕；選擇傳送給 Claude 或 Codex；筆記標示 Codex has replied。" width="838"><br>
  <sub>對 Apple Watch 說出的一則筆記，會成為 Mac 上的一個 Codex 工作階段 · 離開家時，手機與手錶需要 <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## 讓 Agent 彼此對話

**延續既有對話。** 當 Agent HUD 接管相容的 Claude Code 或 Codex 工作階段時，你可以為下一輪選擇模型與推理強度。**交還（Hand back）** 會嘗試重新開啟原本的用戶端。如果 Claude 桌面版仍在等待你的第一則訊息，排隊中的 Agent 訊息會在該第一輪對話結束後送達。

**處理等待中的訊息。** 你可以將訊息排入原工作階段佇列、檢視對話，或將其傳送到不帶歷史紀錄的新工作階段。**取消傳送（Cancel sending）** 會停止 Agent HUD 後續的投遞嘗試，但已被用戶端接受的訊息仍可能執行。

**你的 Agent 也在使用 Agent HUD。** 透過內建的 MCP 伺服器，Claude Code 可以請 Codex 工作階段審查變更並取回回覆，或是開啟新工作階段並交接任務。

- **只傳訊息，不交出整段對話**：傳遞的只有 Agent 寫下的訊息本身。專案本身就是它們共享的上下文。
- **打造你自己的介面**：告訴 Agent 你希望 HUD 長什麼樣子，查看預覽，滿意後點擊**儲存（Save）** 即可套用。

[讓 Agent 彼此傳訊](https://agenthud.app/docs/en/mcp/messaging/)

## 支援的 Agent

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD 支援的各款 Agent 標誌排成一列。一道波浪橫越而過：每個標誌甦醒化為機器人開始工作，其中幾個帶著驚嘆號跳起請求核准，完成後露出微笑，再變回原本的標誌" width="840">
  </picture>
</p>

安裝並登入你想追蹤的 Agent，Agent HUD 會自動偵測它們。以下四款支援全部功能：

| Agent | 額度 | 即時狀態 | 核准 | 提問 | 回覆 | 一鍵返回 | Agent 互傳訊息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 需手動開啟 | 需手動開啟 | 需手動開啟 | App | 需手動開啟 |
| **DeepSeek&nbsp;Harness** | 餘額 | ✓ | ✓ | ✓ | ✓ | 視窗 | ✓ |

**已知問題：Antigravity。** 上表中標示為「需手動開啟」的功能預設關閉。Agent HUD 提供兩種方式與 Antigravity 協作，你可以在閱讀風險說明後，於「設定 → Agents → Antigravity → 路由（Route）」中手動開啟其中一種，選擇權完全在你手中。

- **`agy`，Antigravity 的命令列工具（建議）。** [Google 條款](https://antigravity.google/terms)允許此方式。你可以啟動工作階段、列出模型、重新整理額度，並向由 Agent HUD 託管的 CLI 工作階段傳送後續訊息。與 Antigravity 桌面版或 IDE 互動時，即使對話處於閒置狀態，也必須使用 Language Server。`agy` 有一個已知臭蟲：自 1.5.17 起，新啟動的 `agy` 可能會接管另一個 `agy` 正在執行的對話（[antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)），這可能會干擾你的工作並消耗額度，有時甚至消耗大量額度。我們在 1.5.18 與 1.5.21 上重現了此問題，且無法從外部預防，因此建議僅在沒有其他 Antigravity CLI 工作階段運作時使用此路由。
- **Antigravity 的本機 Language Server。** 可啟用上表所有「需手動開啟」的功能，包含桌面應用程式中的對話。Google 支援人員曾表示，第三方應用程式[絕不應呼叫此內部介面](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)；Google 條款僅允許使用受支援的介面，並註明違反條款可能導致 Antigravity 存取權遭到停權（提供申訴管道）。我們建議改用 `agy`。

無論開啟哪一種路由或皆不開啟，「一鍵返回」都只會開啟 Antigravity 或工作階段所在的資料夾，無法定位至特定對話；Agent HUD 也絕不會讀取 Antigravity 儲存的登入資訊。未開啟任何路由時，工作階段、Token、即時狀態以及來自 CLI 狀態列的額度仍可正常運作；在無法安裝狀態列的 Windows 上，則需要開啟其中一種路由才能檢視額度。詳情請見[我們向 Google 提出的問題](https://github.com/google-antigravity/antigravity-cli/issues/2053)與 [#214](https://github.com/jazzenchen/agent-hud-open/issues/214)。

<details>
<summary><strong>其餘 25 款 Agent，以及各款支援的功能</strong></summary>

| Agent | Token 與工作階段 | 額度 | 即時狀態 | 核准 | 提問 | 回覆 | 一鍵返回 | 輪次與呼叫 | Agent 互傳訊息 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 餘額 | ✓ | ✓ | ✓ | ✓ | 視窗 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 需手動開啟 | 需手動開啟 | 需手動開啟 | App | ✓ | 需手動開啟 |
| **Gemini&nbsp;Desktop** | 工作階段 | 手動 |  |  |  |  | ✓ |  |  |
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

macOS 上的 Gemini Desktop 會依本機 ID 列出快取的對話，並可在 Gemini 中開啟。具備本機任務資料夾的項目會辨識為 Task。Gemini 會加密標題與訊息。「**額度與 Task 核准提醒**」預設為關閉；請在 Agent HUD 的 **設定 → Agents → Gemini Desktop** 中啟用，並在系統提示時授予「輔助使用」權限。若要讀取額度，請在 Gemini 英文介面開啟 **Settings → Usage limits**，再於 Agent HUD 重新整理。Code 模式與 Antigravity 共用工作階段，用量僅於 Antigravity 下計算一次。啟用「輔助使用」後，HUD 也會針對 Gemini 視窗中顯示的 Task 資料夾權限卡片發出提醒，請在 Gemini 中核准或取消。

**受限**的互傳訊息表示訊息只會在該工作階段的某一輪結束時送入：閒置的工作階段不會收到訊息，直到你在那裡開啟下一輪對話。

**Kimi**：只要 Kimi Code 應用程式或 `kimi web` 處於開啟狀態，閒置的 Kimi Code 工作階段即可立即接收訊息，其他 Agent 也能啟動新的 Kimi Code 工作階段。此功能預設開啟；若要停用，請在「設定 → Agents → Kimi Code」中關閉 Kimi Code 的 KAP 伺服器。Agent HUD 使用 [Kimi 為其他 Agent 公開的文件化協定 KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)，絕不會自行啟動 Kimi Code。關閉此選項或 Kimi Code 未開啟時，訊息仍會在工作階段的某一輪結束時送入。

此外也支援讀取 **GLM Coding Plan**、**OpenCode Go**、**MiniMax** 與 **Volcengine Ark** 的方案額度。Qoder 包含 Qoder CN 與 QoderWork，TRAE 包含 TRAE CN，Devin 包含 CLI 與 Devin Desktop。Codex CLI 的核准功能需先在 Codex 中信任其 hook（Codex 應用程式無需設定）；DeepSeek Harness 的核准與提問需要 Agent HUD 外掛（設定 → Agents → DeepSeek）；Copilot 的核准與額度需分別在設定中開啟。Qoder、WorkBuddy 與 TRAE 的額度需先在 Agent HUD 內建視窗中登入廠商網站後才會顯示。TRAE 不回報 Token，因此僅顯示工作階段，且需開啟其全域 Hooks 才會執行 Agent HUD 的 hooks。Qoder 僅在使用自備金鑰的模型或設定 `QODER_EXPOSE_TOKEN_USAGE` 時記錄 Token（進而顯示輪次明細）。一鍵跳回終端機窗格需要 iTerm2；Cursor 可直接開啟雲端 Agent 的對話，但本機對話只能開啟對應資料夾。DeepSeek Harness 的一鍵返回在 macOS 與 Windows 上皆僅會將桌面版視窗帶到最前，尚無法定位至特定工作階段；Windows 上的連結已帶入工作階段資訊，待 Harness 支援後即可直接開啟。在[Agent 互傳訊息](https://agenthud.app/docs/en/mcp/messaging/)中標示為「受限」的 Agent 僅在自身輪次結束時接收訊息、閒置時不接收，且無法被啟動新工作階段；僅互動式 Qoder CLI 工作階段可在閒置時接收。OpenCode 2、Qoder CN 與 QoderWork 僅接收 Agent 訊息而不傳送。Factory Droid 的額度需要 Factory API 金鑰，Devin 的額度則來自其 CLI 的本機快取。Cursor 的 Token 需使用 Cursor 3.27 或更新版本。Grok Bot 的機器人執行於 Cursor 伺服器上，由該伺服器回報各機器人的每日 Token；已合併至 SuperGrok 的帳號不會回報此資料，因此僅顯示工作階段。當 Cursor 登入該 Bot 帳號時，Grok Bot 的每週額度亦來自同一伺服器，否則讀取 Bot 本身僅於使用時重新整理的快取。已合併至 SuperGrok 的帳號由 Cursor 與 Grok Bot 共用同一組每週額度，Cursor 區塊會依 Cursor 的顯示方式呈現。

</details>

## 掌握你的 Token 用量

**額度告訴你還剩多少，Token 用量讓你看懂它是怎麼花掉的**：哪些 Agent、模型與工作階段，以及隨時間的變化趨勢。

<p align="center">
  <img src="docs/art/statistics.png" alt="統計視窗中一整年的資料：Token 總量、依 API 牌價估算的價值、訂閱方案回本的倍數、一整年的每日熱力圖、依模型堆疊的每日 Token，以及各個 Agent 的佔比。" width="838">
</p>

| 維度 | 可追蹤項目 |
| --- | --- |
| **時間** | 今天、近 7 天、30 天、90 天或一整年。每一筆 Token 紀錄都留在你的電腦上。 |
| **Agent&nbsp;與模型** | 各個 Agent 的佔比、Token 與費用，以及背後使用的模型。 |
| **工作階段與輪次** | 工作階段的 Token（含子 Agent 的部分）、上下文佔用率與快取命中率。 |
| **費用與方案** | 依牌價估算的費用，以及各訂閱方案的用量換算成 API 價格的價值。 |

## 極致輕量

**HUD 需要全天候運作，輕巧省資源本身就是體驗的一部分。** 以下是在真實 Mac 閒置狀態下實測的數據，而非口頭宣稱：

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>約 7%</h3>單核 CPU</td>
    <td align="center" width="33%"><h3>約 240 MB</h3>記憶體</td>
    <td align="center" width="33%"><h3>約 0.1 Wh</h3>8 小時工作日的耗電量</td>
  </tr>
</table>

採用 Tauri 2 建置：Rust 核心、React 介面，以及針對各作業系統的精簡原生層。目前支援 macOS 與 Windows，Linux 處於預覽階段。[測量方式](docs/performance.md#measured-footprint)

## Agent HUD Remote

**無論身在何處，你的 Agent 都在身邊。** 在同一網路下，標記 ✓ 的功能全部免費。Remote 透過你自己的 iCloud 將它們延伸至任何網路，並解鎖標記 ★ 的功能。

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| 額度、餘額、Token 統計與工作階段 | ✓ | ✓ |
| 對話紀錄，以及向 Agent 傳送訊息 | ★ | ★ |
| 工具呼叫、提問與計畫 | ★ | ★ |
| 口述筆記自動轉為新的工作階段 | ★ | ★ |
| 提醒與即時動態 | ★ | ★ |

<sub>✓ 免費使用 · ★ 需要訂閱</sub>

**於 App Store 訂閱**，在 iPhone App 內完成：[中國大陸](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [國際版](https://apps.apple.com/us/app/agent-hud/id6812113619)

## 守護你的資料安全

- **在你的電腦上讀取**：僅讀取 Agent 本身已保存的紀錄，用量歷史保存在本機資料庫中。
- **向各廠商讀取**：使用 Agent 既有的登入狀態取得額度與餘額，任何讀取都不會向模型發送訊息。
- **上傳**：從本原始碼建置的版本不上傳任何資料。

發行版傳送至 iPhone 與 Apple Watch 的內容以及加密方式，請見[你的資料](docs/data.md)。

## 社群

歡迎到 [Discord](https://discord.gg/cpTPDgWwXR)、[X (@Jazzen_Chen)](https://x.com/Jazzen_Chen)、微信群或 [issues](https://github.com/jazzenchen/agent-hud-open/issues) 提出問題、想法或回報錯誤。

使用微信掃描 QR Code 加入 **Agent Hud 交流 02**。

<p><img src="docs/art/wechat-group.png" alt="Agent Hud 交流 02 微信群 QR Code" width="220"></p>

有效期限至 2026 年 12 月 31 日（中國時間）。若 QR Code 過期或群組已滿，歡迎到 Discord 找我。

## 更多資訊

[即將推出](docs/roadmap.md) · [常見問題](docs/common-questions.md) · [從原始碼建置](docs/build-from-source.md) · [文件](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [微信群](#社群) · [Apache-2.0](LICENSE)

## Star History

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
