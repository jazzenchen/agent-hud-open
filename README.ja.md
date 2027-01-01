<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  複数の AI コーディングエージェントを一つのワークベンチで連携させ、端末をまたいでセッション、承認、使用量を管理できます。
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#インストール"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#インストール"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#モバイルアプリ"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#モバイルアプリ"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#ブラウザ拡張機能"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac 版 Agent HUD をダウンロード" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store：iPhone と Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="ソースコードから Agent HUD をビルド" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="このコンピュータ自身のアドレスでブラウザウィンドウに開かれた Agent HUD のページ。左側にはこのコンピュータ上のセッションがプロジェクトごとにグループ化され、各エージェントのロゴ、別のセッションから開始された子セッション、そして「1 waiting」と表示された 2 つのセッションが並んでいる。中央には Claude Code の会話があり、チェックアウトテスト実行のリクエストと Deny / Allow ボタン、返信欄の下にはモデル・思考レベル・権限の選択が表示されている。右側には Timeline タブがあり、セッションのターンが 1 本の線上に並び、他エージェントとのメッセージが分岐しており、折りたたまれた分岐は +2 と表示されている。左下には各エージェントのクォータまたは残高がある。" width="838"><br>
  <sub>デスクトップ配布版のワークベンチ · プロジェクト別のセッション、ツールの承認、返信のタイムライン · サンプルデータ</sub>
</p>

<p align="center">
  <a href="#インストール">インストール</a> · <a href="#インストール用プロンプト">インストール用プロンプト</a> · <a href="#対応エージェント">対応エージェント</a> · <a href="https://agenthud.app">公式サイト</a> · <a href="https://agenthud.app/docs/en/">ドキュメント</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#コミュニティ">WeChat グループ</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <strong>日本語</strong> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## インストール

エージェントを実行するパソコンにデスクトップ版をインストールします。スマートフォンをペアリングすると、セッションと使用量を確認できます。

| 環境 | パッケージ | 要件 |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple シリコン `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 以降 |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 または 11、x64 |
| [Linux プレビュー版](https://agenthud.app/linux) | `.deb` または `.AppImage` | x86_64。AppImage には FUSE 2 が必要な場合があります。 |
| [iPhone と Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Apple Watch を iPhone とペアリング |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | 署名済み APK、手動更新 | Android 8.0 以降 |

デスクトップ版は GitHub Releases の **Assets** から選び、同じリリースの `SHA256SUMS` と照合してください。Windows 版と Linux 版は未署名です。Android Beta は別のプレリリースで配布しています。

### コマンドラインからのインストール

macOS では Homebrew を利用できます。

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Node.js 20 以降では公式インストーラーを使えます。ベータ版を含む対応リリースを選び、インストール前にファイルを検証します。

```sh
npx @agenthud/install
```

起動時に実行ファイルのパスを各クライアントのフックに登録するため、インストール先は 1 台につき 1 か所にしてください。

### インストール用プロンプト

パソコンを操作できるコーディングエージェントに次の英語の指示を渡します。デスクトップ版と Chrome 拡張機能 3 種が対象です。不要な拡張機能は一覧から削除できます。

<details>
<summary><strong>Install and configure Agent HUD</strong> · 展開して全文をコピー</summary>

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

[初期設定](https://agenthud.app/docs/en/getting-started/install/) · [インストーラーのオプション](src/apps/installer/README.md) · [ソースからビルド](https://agenthud.app/docs/en/developers/build-and-release/)

**公開範囲**　ローカルエンジン、デスクトップ HUD、MCP サーバー、[LAN プロトコル](https://agenthud.app/docs/en/developers/local-network-protocol/) は [Apache-2.0](LICENSE) で公開しています。Web ワークベンチ、パソコン間のペアリング、Agent HUD Remote はデスクトップ配布版で利用できます。

## Communication

**エージェント間の通信とタスクの委任**

内蔵の Model Context Protocol（MCP）サーバーが異なるクライアントのセッションをつなぎます。既存のセッションに依頼するか、許可されたフォルダに新規セッションを作成できます。受信側は自身の作業ディレクトリと権限で処理し、元のメッセージに返信します。

<details>
<summary>MCP の呼び出しと配信状態</summary>

| 手順 | ツール | 操作 |
| --- | --- | --- |
| 端末の選択 | `list_devices` | 以降の呼び出しでも同じ `device` を使います。ローカルでは省略できます。 |
| 検索 | `list_sessions` | 対象のセッションと新規作成可能なフォルダを確認します。 |
| 委任 | `send_message` / `start_session` | 既存または新規セッションに依頼し、メッセージ ID を保存します。 |
| 返信 | `reply_message` | 元の ID に結果を紐付けます。 |
| 結果の確認 | `get_message` | 送信側が状態と返信を取得します。 |

配信、実行、返信は別々に記録されます。配信後も実行待ちの場合があります。タイムアウト時は再送前に元の状態を確認してください。

**設定 → エージェント → エージェント間のメッセージ** で返信の要否、実行中のターンへの割り込み、新規セッションの作成先を設定します。

[配信と受領確認](https://agenthud.app/docs/en/mcp/messaging/) · [MCP ガイド](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**ペアリングとリモートアクセス**

セッションとファイルはエージェントを実行するパソコンに残ります。接続中はスリープを避け、Agent HUD を起動しておきます。

| 接続先 | 経路 | 条件 |
| --- | --- | --- |
| Web ワークベンチ | LAN または Tailscale | 無料。ブラウザごとに許可が必要 |
| パソコン間 | LAN または Tailscale | ペアリング後、無料で相互にセッションを参照し、タスクを委任可能 |
| iPhone、Apple Watch | 同じネットワーク | 使用量とセッション概要の確認は無料 |
| Android Beta | 同じ信頼できる LAN | QR コードでペアリングし、使用量とセッションを同期 |
| Agent HUD リレーまたは iCloud | インターネット | パソコンごとに Remote のシートが必要 |

直接接続には **設定 → リモート → ローカルネットワークからのアクセスを許可** を有効にします。無効にすると LAN、Tailscale、ローカル Web サーバーが停止します。ペアリング、iCloud、リレーは維持されます。

<details>
<summary>ブラウザの許可</summary>

1. **設定 → Workbench → ブラウザ → ほかのブラウザを接続** で経路を選び、**リンクを表示** をクリックします。
2. 対象のブラウザでリンクを開くか、スマートフォンのカメラでコードを読み取ります。
3. 両画面の 6 桁の数字が一致したら、パソコンで **許可** を選びます。

LAN のページは HTTP を使うため、信頼できるネットワークでのみ利用してください。Chrome 拡張機能は不要です。

</details>

### パソコン同士のペアリング

**設定 → リモート** で **Computer link** をコピーし、5 分以内にもう一方に貼り付けて接続します。リンクは 1 回限りで、期限後もペアリングは有効です。信頼できるパソコンだけを登録し、**設定 → リモート → デバイス** で削除できます。

### モバイルアプリ

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · セッション一覧" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · 会話" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · 使用統計" width="32%"><br>
  <sub>iPhone · セッション一覧 · 会話 · 使用統計 · サンプルデータ</sub>
</p>

**iPhone と Apple Watch** 同じ Apple Account の Mac と iPhone は自動接続できます。手動の場合はパソコンで **設定 → リモート → 電話を接続 → QR コードを表示** を選び、iPhone の Agent HUD で読み取り、パソコンで確認します。Apple Watch はペアリングした iPhone 経由で接続します。 [中国本土の App Store](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [米国の App Store](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** 初回はサンプルデータを表示します。同じ信頼できる LAN で **設定 → 接続 → スキャンしてコンピューターを追加** からパソコンのペアリングコードを読み取ると、実際のセッションと使用量に切り替わります。ホーム画面のウィジェットも使えます。

### Agent HUD Remote

Remote のシートはパソコン単位です。iPhone と Apple Watch で会話の閲覧、送信、承認、通知やライブアクティビティの受信ができます。操作は[クライアント](#対応エージェント)によって異なります。

<details>
<summary>シートの割り当てと接続確認</summary>

1. iPhone で購読するか、パソコンの **設定 → サブスクリプション** にライセンスキーを入力します。
2. **設定 → リモート** で **このコンピュータにシートを使う** を有効にします。Mac では **iCloud を優先** も選べます。リアルタイム更新、ファイル転送、iCloud が使えない場合はリレーを利用することがあります。
3. iPhone をモバイル通信に切り替え、最新のセッションと更新時刻を確認します。

</details>

## Continuity

**セッションの引き継ぎ、返却、承認**

デスクトップ、Web、許可済みのスマートフォンで同じセッションを開けます。テストのコマンドと作業ディレクトリをスマートフォンで確認して承認または拒否し、パソコンのタイムラインでメッセージ、ツールの要求、ファイル変更を追えます。

| 操作 | 動作 |
| --- | --- |
| 自動引き継ぎ | **設定 → Workbench → Auto take over on send** を有効にすると、ユーザーの送信時に待機中または休止中の Claude Code、Codex を引き継ぎます。エージェント間の送信は対象外です。 |
| 続行 | 文脈を維持し、次のターンのモデルと推論の強度を選べます。 |
| 自動返却 | 指定の待機時間後に制御を戻し、元のアプリまたはターミナルで再度開こうとします。 |
| 送信の取り消し | 以降の配信を停止します。受領済みの処理は実行される場合があります。 |

Claude デスクトップ版の初回ターンが終わるまで他のエージェントからのメッセージは保留されます。未配信分は待機させるか、履歴を引き継がない新規セッションに転送できます。

<p align="center">
  <img src="docs/art/watch.png" alt="Apple Watch の 4 つの画面：新しいメモを録音中、テキスト化されたメモと Send to an agent ボタン、Claude または Codex への送信選択、Codex has replied と表示されたメモ。" width="838"><br>
  <sub>Apple Watch でタスクを口述し、Mac の Codex に送り、iPhone で続ける</sub>
</p>

## Observability

**セッションの状態、利用枠、費用**

画面の端で実行中、承認待ち、新着返信を確認できます。カーソルを合わせると、アカウント別の利用枠、リセット時刻、残高、過去 24 時間のトークン数が表示されます。対応クライアントでは HUD 上で承認や回答ができます。

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="MacBook のノッチに表示された Agent HUD のデモ。赤・黄・緑のクォータセグメントでグローが呼吸するように光る。ホバーするとパネルが開き、Claude と Codex のクォータ、DeepSeek の残高、過去 24 時間のトークンとセッションが表示され、クリックすると Claude のクォータが消費レートに切り替わる。続いて Claude がテストスイート実行の許可を求め、Allow once で応答すると、返信が New reply 通知として届き、カードに Return to session が表示される" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="ディスプレイ左端に配置されたシンプルモードのデモ。5 つのエージェントロゴがクォータリングの中に並び、続いてパーセンテージと残高を表示する。ロゴにホバーするとそのエージェントのクォータが 1 行で表示され、クリックすると Claude のカードが開き、上限・消費レート・24 時間トークンバーが表示される。権限リクエストに Allow once で応答し、Return to session 付きの New reply 通知が開いたあと、HUD を画面上端へドラッグして戻す" width="380"><br>
  <sub>MacBook のノッチと画面端のフローティング表示 · サンプルデータ</sub>
</p>

各エージェントの発光色は最も消費率の高い利用枠に従い、標準では 70% で黄色、90% で赤になります。

### 使用統計

<p align="center">
  <img src="docs/art/statistics.png" alt="1 年分の統計ウィンドウ：トークン数、API 定価換算の金額、プランの元を何倍取ったか、1 年間の日別ヒートマップ、モデル別に積み上げた日次トークン、各エージェントの割合。" width="838">
</p>

| 分類 | 指標 |
| --- | --- |
| 期間 | 今日、過去 7 日、30 日、90 日、1 年 |
| エージェントとモデル | トークン数、構成比、推定費用 |
| セッションとターン | メインとサブエージェントのトークン、コンテキスト使用率、キャッシュヒット |
| サブスクリプション | API の公示価格に換算して料金と比較 |

費用は利用記録と価格に基づく推定値です。実際の請求は提供元でご確認ください。

## Extensibility

**拡張機能、ローカルプラグイン、イベント購読**

### ブラウザ拡張機能

Chrome の Native Messaging で Web セッションを同期し、送信、新規会話、生成停止、元のタブへの移動ができます。ホストは内蔵されており、別途 Node.js ブリッジを導入する必要はありません。

| 拡張機能とソース | サイト | 拡張機能 ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (Dot を含む) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>インストールと接続確認</summary>

1. 各リポジトリの **Code → Download ZIP** で取得し、固定のフォルダに展開して保持します。
2. `chrome://extensions` で**デベロッパー モード**を有効にし、**パッケージ化されていない拡張機能を読み込む**で `manifest.json` のある `extension/` を選び、ID を照合します。
3. **Agent HUD → 設定 → 試験的 → カスタムエージェント → Agent plugins** で **更新** を選び、有効にします。
4. サイトにログインして会話を再読み込みし、ワークベンチから元のタブに戻れるか確認します。検出されない場合は Chrome のプロファイルを確認します。

</details>

### 開発者向けインターフェース

| 種類 | 用途 | 資料 |
| --- | --- | --- |
| プラグイン | セッションやターンの状態を通知し、タスクを受けて結果を返します。`npm run mock` でオフライン検証できます。 | [Pi の例](examples/pi-agent/README.md) |
| イベント購読 | **設定 → 試験的 → カスタムプラグイン** でイベントを選び、ローカルコマンドや Webhook で受信します。 | [仕様とログの例](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| HUD ツール | MCP でレイアウト、部品、使用量表示を編集し、プレビュー後に保存して反映します。 | [MCP ガイド](https://agenthud.app/docs/en/mcp/) |

## 対応エージェント

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD が対応するエージェントのロゴが 1 列に並んでいる。波が左から右へ通り抜けると、各ロゴがボットになって動き出し、いくつかは感嘆符を付けて跳ねて承認を求め、作業を終えると笑顔になって再びロゴに戻る" width="840">
  </picture>
</p>

インストール済みのクライアントは自動検出されます。主な例を以下に、その他の対応状況と制限を詳細表に示します。

| エージェント | クォータ | ライブステータス | 承認 | 質問 | 返信 | ワンクリックで戻る | エージェント間メッセージ |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | オプトイン | オプトイン | オプトイン | アプリ | オプトイン |
| **DeepSeek&nbsp;Harness** | 残高 | ✓ | ✓ | ✓ | ✓ | ウィンドウ | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity の接続と権限</summary>

Agent HUD は自身が開始した CLI セッションを `agy` で管理します。**設定 → エージェント → Antigravity** で、他のエージェントからのメッセージとローカル言語サーバーの設定を個別に確認できます。

- **`agy`（Antigravity のコマンドラインツール・推奨）。** [Google の利用規約](https://antigravity.google/terms)で認められています。セッション開始、モデル一覧の取得、クォータ更新、Agent HUD が管理する CLI セッションへの追加メッセージ送信が可能です。Antigravity Desktop や IDE とのやり取りには、会話がアイドル状態であっても Language Server が必要です。旧版の `agy` は[実行中のセッションに干渉](https://github.com/google-antigravity/antigravity-cli/issues/1884)し、クォータを余分に消費することがあります。Agent HUD は自身が開始したセッションを専用フォルダに保存します。[1.5.22 と 1.6.5 のテスト結果](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165)をご覧ください。
- **Antigravity のローカル Language Server。** デスクトップアプリを含め、上表のすべてのオプトイン機能が利用できます。ただし Google のサポートは、サードパーティ製アプリが[この内部インターフェースを呼び出すべきではない](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)と明言しており、Google の利用規約でもサポート対象外のインターフェース利用は禁止され、違反した場合は Antigravity へのアクセスが停止される可能性がある（異議申し立て手段あり）と定められています。代わりに `agy` の利用を推奨します。

いずれのルートを有効にした場合もしない場合も、「ワンクリックで戻る」が開くのは Antigravity 本体またはセッションのフォルダであり、個別の会話ではありません。また Agent HUD が Antigravity に保存されたサインイン情報を読み取ることは一切ありません。ルートを有効にしなくても、セッション、トークン、ライブステータス、CLI ステータスライン経由のクォータは動作します。詳細：[Google への質問](https://github.com/google-antigravity/antigravity-cli/issues/2053)および [#214](https://github.com/jazzenchen/agent-hud-open/issues/214)。

</details>

<details>
<summary>対応機能の一覧と制限</summary>

| エージェント | トークンとセッション | クォータ | ライブステータス | 承認 | 質問 | 返信 | ワンクリックで戻る | ターンと呼び出し | エージェント間メッセージ |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 残高 | ✓ | ✓ | ✓ | ✓ | ウィンドウ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | オプトイン | オプトイン | オプトイン | アプリ | ✓ | オプトイン |
| **Gemini&nbsp;Desktop** | セッション | 手動 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 制限あり |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | プロジェクト | 制限あり | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | セッション | ✓ | ✓ |  |  | ✓ |  |  | 制限あり |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | 制限あり |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | 制限あり |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | 制限あり |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**配信の制限**

**制限あり** の場合は通常ターン終了時に受信し、新規セッションの作成はできません。対話型 Qoder CLI は待機中も受信できます。OpenCode 2、Qoder CN、QoderWork は受信のみです。

**クライアントの設定**

| クライアント | 条件と制限 |
| --- | --- |
| Codex | Codex CLI でフックのパスを確認し、承認に使うフックを信頼します。 |
| DeepSeek Harness | **設定 → エージェント → DeepSeek** のプラグインで承認と質問に対応します。macOS と Windows では既存のウィンドウを前面に表示します。 |
| Gemini Desktop | macOS では暗号化された会話をローカル ID で表示し、作業フォルダがあれば Task と表示します。コードモードの使用量は Antigravity にのみ計上します。 |
| Kimi Code | Kimi Code または `kimi web` の実行中は [KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) で待機中の受信と新規作成が可能です。無効時や停止中はターン終了まで待ちます。自動起動はしません。 |
| GitHub Copilot CLI | 承認と利用枠の確認を個別に有効にします。 |
| Cursor | トークン集計は 3.27 以降です。クラウドでは会話、ローカルではフォルダを開きます。 |
| Grok Build | macOS で Grok Build を開くと、Agent HUD からテキストの会話を開始、再開できます。従来の Agents Window のサイドバーには新しい会話が表示されない場合があります。 |
| Qoder, WorkBuddy, TRAE | 利用枠はアプリ内でログインして確認します。TRAE はグローバルフックが必要でセッションのみ表示します。Qoder のトークンとターンには自分のキーまたは `QODER_EXPOSE_TOKEN_USAGE` が必要です。 |
| Factory Droid, Devin | Factory API キーが必要です。Devin は CLI のキャッシュを参照します。 |
| Grok Bot | 日別トークンは Cursor のサーバーから取得します。週間枠は同一アカウントならサーバー、その他はローカルキャッシュを参照します。SuperGrok 統合後はセッションのみで、共有枠は Cursor に表示します。 |

Gemini Desktop の **使用枠と Task の承認通知** は初期状態では無効です。**設定 → エージェント → Gemini Desktop** で有効にし、アクセシビリティを許可します。英語版 Gemini の **Settings → Usage limits** を開いて HUD を更新します。Task のフォルダは Gemini で承認します。

ターミナルペインへの移動には iTerm2 が必要です。Qoder は Qoder CN と QoderWork、TRAE は TRAE CN、Devin は CLI とデスクトップを含みます。GLM Coding Plan、OpenCode Go、MiniMax、Volcengine Ark の利用枠にも対応します。

</details>

## コミュニティ

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [貢献ガイド](CONTRIBUTING.md)

不具合の報告には OS、アプリとクライアントのバージョン、再現手順を添え、ログや画像からキー、ペアリングコード、個人の会話を削除してください。

### WeChat グループ · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="WeChat グループ · QR" width="232"></p>

有効期限は 2027 年 1 月 7 日まで（北京時間）です。期限切れまたは満員の場合は Discord をご利用ください。

[ロードマップ](https://agenthud.app/docs/en/help/coming-soon/) · [よくある質問](https://agenthud.app/docs/en/help/compare/) · [開発資料](https://agenthud.app/docs/en/developers/architecture/) · [リリースタグ](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### スター数の推移

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
