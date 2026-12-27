<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>すべての AI エージェントを、ひとつのワークベンチに。</strong><br>
  画面の端に。iPhone に。Apple Watch に。
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac 版 Agent HUD をダウンロード" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store：iPhone と Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="ソースコードから Agent HUD をビルド" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">公式サイト</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#コミュニティ">WeChat グループ</a> · <a href="#対応エージェント">対応エージェント</a> · <a href="docs/README.md">ドキュメント</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <strong>日本語</strong> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="このコンピュータ自身のアドレスでブラウザウィンドウに開かれた Agent HUD のページ。左側にはこのコンピュータ上のセッションがプロジェクトごとにグループ化され、各エージェントのロゴ、別のセッションから開始された子セッション、そして「1 waiting」と表示された 2 つのセッションが並んでいる。中央には Claude Code の会話があり、チェックアウトテスト実行のリクエストと Deny / Allow ボタン、返信欄の下にはモデル・思考レベル・権限の選択が表示されている。右側には Timeline タブがあり、セッションのターンが 1 本の線上に並び、他エージェントとのメッセージが分岐しており、折りたたまれた分岐は +2 と表示されている。左下には各エージェントのクォータまたは残高がある。" width="838"><br>
  <sub>すべてのエージェントのセッションを 1 ページに、自分のコンピュータから配信 · サンプルデータ</sub>
</p>

あなたのコンピュータ上で動く AI エージェントたちを、Agent HUD が 1 か所にまとめます。誰が作業中で誰が返答を待っているのかを把握し、会話を引き継ぎ、次の判断を下せます。デスクにいるときも、席を離れたあとも。

## インストール

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac（Homebrew）
npx @agenthud/install                            # Mac、Windows、Linux（Node.js）
```

または[リリース版](https://agenthud.app/mac)を直接ダウンロードできます。Agent HUD が役に立ったら、Star を付けていただけると他の人にも見つけてもらいやすくなります。

## ひとつのワークベンチを、どのブラウザからでも

**すべてのセッションを 1 か所に。** [リリース版](https://agenthud.app/mac)は上のページをあなたのコンピュータ自身から配信します。そのコンピュータからはもちろん、同じネットワーク上のスマートフォン、タブレット、別のコンピュータからも開けます。

- **待機中のセッションを一目で把握**：すべてのセッションをプロジェクトごとにまとめ、各エージェントのアイコン付きで表示します。
- **その場で承認**：ツール呼び出しの許可・拒否、質問への回答、返信、新規セッションの開始まで完結できます。
- **作業の進行を追跡**：計画の進み具合や、エージェントが各ファイルに加えた変更内容を確認できます。

## 画面の端に

**エージェントの状況をひと目で。** 画面の端を見れば、誰がまだ作業中で、誰が完了し、誰があなたの返答を待っているのかがすぐに分かります。

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="MacBook のノッチに表示された Agent HUD のデモ。赤・黄・緑のクォータセグメントでグローが呼吸するように光る。ホバーするとパネルが開き、Claude と Codex のクォータ、DeepSeek の残高、過去 24 時間のトークンとセッションが表示され、クリックすると Claude のクォータが消費レートに切り替わる。続いて Claude がテストスイート実行の許可を求め、Allow once で応答すると、返信が New reply 通知として届き、カードに Return to session が表示される" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="ディスプレイ左端に配置されたシンプルモードのデモ。5 つのエージェントロゴがクォータリングの中に並び、続いてパーセンテージと残高を表示する。ロゴにホバーするとそのエージェントのクォータが 1 行で表示され、クリックすると Claude のカードが開き、上限・消費レート・24 時間トークンバーが表示される。権限リクエストに Allow once で応答し、Return to session 付きの New reply 通知が開いたあと、HUD を画面上端へドラッグして戻す" width="380"><br>
  <sub>MacBook のノッチに収まるノッチモード · どの画面端にも置けるシンプルモード · サンプルデータ</sub>
</p>

- **グロー**：エージェントごとに 1 色、最も使用率の高いクォータに応じて色が変化します。通常は緑、70% 以上で黄、90% 以上で赤になります。
- **ホバー**：クォータとリセット時刻、残高、過去 24 時間のトークン数、セッション一覧を表示します。
- **リクエスト**：HUD 上でそのまま承認・拒否・回答でき、ワンクリックで元のセッションへ戻れます。

## iPhone で

**判断が必要なときも、足を止めない。** iPhone から進捗を確認し、返信を読み、会話を続けられます。あなたにしか決められない場面にエージェントが差し掛かったら、そのまま手元で回答できます。

<p align="center">
  <img src="docs/art/phone.png" alt="iPhone 上の Agent HUD。ホーム：Claude の週間上限と承認待ちのリクエスト。セッション：今日のトークン数とプロジェクト別のセッション一覧（別セッションから起動されたセッションはその下にネスト表示）。個別セッション画面：Conversation、Timeline、Tasks、Changes タブと会話内のリクエスト。" width="838">
</p>

## Apple Watch で

**手首から始めて、iPhone で続ける。** 手首を上げてアイデアを話すだけで、自宅の Mac 上にセッションが立ち上がります。返信はそのまま Watch に届きます。

<p align="center">
  <img src="docs/art/watch.png" alt="Apple Watch の 4 つの画面：新しいメモを録音中、テキスト化されたメモと Send to an agent ボタン、Claude または Codex への送信選択、Codex has replied と表示されたメモ。" width="838"><br>
  <sub>Apple Watch に話しかけたメモが Mac 上の Codex セッションに · 外出先からの iPhone / Watch 連携には <a href="#agent-hud-remote">Agent HUD Remote</a> が必要です</sub>
</p>

## エージェント同士を会話させる

**会話を引き継ぐ。** Agent HUD が対応する Claude Code または Codex のセッションを管理している場合、次のターンで使用するモデルや推論レベル（reasoning effort）を選択できます。**Hand back** を選ぶと、元のクライアントでセッションを開き直そうとします。Claude Desktop があなたの最初のメッセージを待っている間、キューに入った他エージェントからのメッセージはその最初のターンのあとに届けられます。

**待機中のメッセージを扱う。** 元のセッションにメッセージをキュー投入したり、会話を確認したり、履歴を引き継がず新しいセッションへ送信したりできます。**Cancel sending** を押すと Agent HUD による以降の配信試行が停止します（すでにクライアントに受理されたメッセージはそのまま実行される場合があります）。

**エージェント自身も Agent HUD を使う。** 内蔵 MCP サーバーを通じて、Claude Code が Codex セッションに変更レビューを依頼して結果を受け取ったり、新しいセッションを立ち上げてタスクを引き継いだりできます。

- **渡すのはメッセージだけ、会話丸ごとではない**：相手へ届くのはエージェントが書いたメッセージのみ。プロジェクトそのものが共有コンテキストになります。
- **自分好みの UI を作る**：HUD をどんな見た目にしたいかエージェントに伝え、プレビューを確認し、気に入ったら **Save** で保存できます。

[エージェント同士でメッセージをやり取りする](https://agenthud.app/docs/en/mcp/messaging/)

## 対応エージェント

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD が対応するエージェントのロゴが 1 列に並んでいる。波が左から右へ通り抜けると、各ロゴがボットになって動き出し、いくつかは感嘆符を付けて跳ねて承認を求め、作業を終えると笑顔になって再びロゴに戻る" width="840">
  </picture>
</p>

追跡したいエージェントをインストールしてサインインするだけで、Agent HUD が自動的に検出します。次の 4 つはすべての機能に対応しています：

| エージェント | クォータ | ライブステータス | 承認 | 質問 | 返信 | ワンクリックで戻る | エージェント間メッセージ |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | オプトイン | オプトイン | オプトイン | アプリ | オプトイン |
| **DeepSeek&nbsp;Harness** | 残高 | ✓ | ✓ | ✓ | ✓ | ウィンドウ | ✓ |

**既知の問題：Antigravity。** 上表の「オプトイン」機能はデフォルトでオフです。Agent HUD と Antigravity を連携する方法は 2 通りあります。リスクを確認したうえで、Settings → Agents → Antigravity → Route からご自身の判断で手動有効化してください。

- **`agy`（Antigravity のコマンドラインツール・推奨）。** [Google の利用規約](https://antigravity.google/terms)で認められています。セッション開始、モデル一覧の取得、クォータ更新、Agent HUD が管理する CLI セッションへの追加メッセージ送信が可能です。Antigravity Desktop や IDE とのやり取りには、会話がアイドル状態であっても Language Server が必要です。`agy` には既知のバグがあり、1.5.17 以降、新しく起動した `agy` が別の `agy` が実行中の会話を乗っ取ることがあります（[antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)）。作業の妨げになり、クォータを（場合によっては大量に）消費する恐れがあります。1.5.18 および 1.5.21 で再現を確認しており外部から防ぐ手段がないため、他の Antigravity CLI セッションが稼働していないときのみ使用することを推奨します。
- **Antigravity のローカル Language Server。** デスクトップアプリを含め、上表のすべてのオプトイン機能が利用できます。ただし Google のサポートは、サードパーティ製アプリが[この内部インターフェースを呼び出すべきではない](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)と明言しており、Google の利用規約でもサポート対象外のインターフェース利用は禁止され、違反した場合は Antigravity へのアクセスが停止される可能性がある（異議申し立て手段あり）と定められています。代わりに `agy` の利用を推奨します。

いずれのルートを有効にした場合もしない場合も、「ワンクリックで戻る」が開くのは Antigravity 本体またはセッションのフォルダであり、個別の会話ではありません。また Agent HUD が Antigravity に保存されたサインイン情報を読み取ることは一切ありません。ルートを有効にしなくても、セッション、トークン、ライブステータス、CLI ステータスライン経由のクォータは動作します（ステータスラインをインストールできない Windows では、クォータ表示にいずれかのルートが必要です）。詳細：[Google への質問](https://github.com/google-antigravity/antigravity-cli/issues/2053)および [#214](https://github.com/jazzenchen/agent-hud-open/issues/214)。

<details>
<summary><strong>その他 25 のエージェントと各対応機能</strong></summary>

| エージェント | トークンとセッション | クォータ | ライブステータス | 承認 | 質問 | 返信 | ワンクリックで戻る | ターンと呼び出し | エージェント間メッセージ |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 残高 | ✓ | ✓ | ✓ | ✓ | ウィンドウ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | オプトイン | オプトイン | オプトイン | アプリ | ✓ | オプトイン |
| **Gemini&nbsp;Desktop** | セッション | 手動 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 制限あり |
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

macOS 版の Gemini Desktop はキャッシュされた会話をローカル ID で一覧表示し、Gemini で開けます。ローカルのタスクフォルダを持つものは Task として識別されます。Gemini はタイトルとメッセージを暗号化しています。**クォータと Task 承認アラート**はデフォルトでオフです。Agent HUD の **Settings → Agents → Gemini Desktop** で有効にし、求められたらアクセシビリティ権限を許可してください。クォータを読み取るには、英語 UI の Gemini で **Settings → Usage limits** を開き、Agent HUD で更新します。Code モードは Antigravity とセッションを共有しており、Antigravity 側で 1 回のみ集計されます。アクセシビリティを有効にすると、Gemini に表示中の Task フォルダ権限カードも HUD が通知します。承認またはキャンセルは Gemini 上で行ってください。

**制限あり**のメッセージ機能は、そのセッションの 1 ターンが終了したタイミングでのみメッセージを受け取ります。アイドル状態のセッションには、そこで次のターンを開始するまで届きません。

**Kimi**：Kimi Code アプリまたは `kimi web` が起動している間は、アイドル状態の Kimi Code セッションも即座にメッセージを受け取り、他エージェントから新しい Kimi Code セッションを開始できます。デフォルトで有効ですが、停止したい場合は Settings → Agents → Kimi Code で Kimi Code の KAP サーバーをオフにしてください。Agent HUD は [Kimi が他エージェント向けに公開している KAP プロトコル](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)を使用しており、Kimi Code 自体を自動起動することはありません。オフにした場合や Kimi Code が閉じている場合は、セッションのターン終了時にメッセージが届きます。

このほか、**GLM Coding Plan**、**OpenCode Go**、**MiniMax**、**Volcengine Ark** のプランクォータにも対応しています。Qoder には Qoder CN と QoderWork、TRAE には TRAE CN、Devin には CLI と Devin Desktop が含まれます。Codex CLI の承認には Codex 側でフックを信頼する設定が必要です（Codex アプリ版は不要）。DeepSeek Harness の承認と質問には Agent HUD のプラグイン（Settings → Agents → DeepSeek）が必要で、Copilot の承認とクォータはそれぞれ設定で有効にします。Qoder・WorkBuddy・TRAE のクォータは、Agent HUD 内のウィンドウからベンダーのサイトにサインインすると表示されます。TRAE はトークンを報告しないためセッションのみ表示され、グローバルフックを有効にすると Agent HUD のフックが動作します。Qoder は自身の API キーを使うモデル、または `QODER_EXPOSE_TOKEN_USAGE` が設定されている場合にのみトークン（およびターン）を記録します。ターミナルペインへワンクリックで戻るには iTerm2 が必要です。Cursor はクラウドエージェントのチャットを直接開けますが、ローカルチャットはフォルダのみ開きます。DeepSeek Harness のワンクリックで戻る機能は macOS・Windows ともデスクトップアプリのウィンドウを前面に出すのみで、特定セッションへは移動しません（Windows のリンクには将来の Harness 対応に向けてセッション情報が含まれています）。[エージェント間メッセージ](https://agenthud.app/docs/en/mcp/messaging/)で「制限あり」と記されたエージェントはターン終了時にのみメッセージを受け取り、アイドル時は受け取れず新規セッション起動もできません（対話型の Qoder CLI セッションのみアイドル時も受信可能）。OpenCode 2、Qoder CN、QoderWork は受信のみで送信には非対応です。Factory Droid のクォータには Factory API キーが必要で、Devin のクォータは CLI のローカルキャッシュから取得します。Cursor のトークン取得には Cursor 3.27 以降が必要です。Grok Bot のボットは Cursor のサーバー上で動作し、各ボットの 1 日あたりのトークンを返しますが、SuperGrok に統合されたアカウントはこれを返さないためセッションのみ表示されます。Grok Bot の週間クォータは Cursor が同アカウントでサインインしていれば同じサーバーから、そうでなければ使用中のみ更新される Bot 自身のキャッシュから取得します。SuperGrok に統合されたアカウントでは Cursor と Grok Bot で週間上限を共有し、Cursor の表示に沿って Cursor ブロックに表示されます。

</details>

## トークン使用量を把握する

**クォータは残りを教え、トークン使用量はどう使ったかを教えてくれます。** どのエージェント、モデル、セッションで消費され、時間とともにどう推移したかを確認できます。

<p align="center">
  <img src="docs/art/statistics.png" alt="1 年分の統計ウィンドウ：トークン数、API 定価換算の金額、プランの元を何倍取ったか、1 年間の日別ヒートマップ、モデル別に積み上げた日次トークン、各エージェントの割合。" width="838">
</p>

| 切り口 | 追跡できる内容 |
| --- | --- |
| **期間** | 今日、過去 7 日・30 日・90 日、または 1 年間。すべてのトークンデータはあなたのコンピュータ内にとどまります。 |
| **エージェントとモデル** | 各エージェントの割合、トークン数、コスト、および使用されたモデル。 |
| **セッションとターン** | サブエージェント分を含むセッションのトークン数、コンテキスト使用率、キャッシュヒット。 |
| **コストとプラン** | 定価ベースの見積もりと、各プランの使用量を API 価格に換算した金額。 |

## 軽快なフットプリント

**HUD は一日中常駐するものだからこそ、軽さも体験の一部です。** 公称値ではなく、実機の Mac（アイドル時）での実測値です：

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>約 7%</h3>CPU 1 コアあたり</td>
    <td align="center" width="33%"><h3>約 240 MB</h3>メモリ</td>
    <td align="center" width="33%"><h3>約 0.1 Wh</h3>8 時間稼働あたり</td>
  </tr>
</table>

Tauri 2 で構築：Rust コア、React UI、そして各 OS 向けの薄いネイティブ層。現在は macOS と Windows に対応し、Linux はプレビュー版です。[計測方法](docs/performance.md#measured-footprint)

## Agent HUD Remote

**どこにいても、エージェントと一緒に。** 同じネットワーク内であれば ✓ マークの機能はすべて無料です。Remote を使うと、あなた自身の iCloud を経由してどのネットワークからでも利用でき、★ マークの機能も追加されます。

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| クォータ、残高、トークン統計、セッション | ✓ | ✓ |
| 会話の閲覧とエージェントへのメッセージ送信 | ★ | ★ |
| ツール呼び出し、質問、プラン | ★ | ★ |
| 音声メモから新しいセッションを開始 | ★ | ★ |
| アラートとライブアクティビティ | ★ | ★ |

<sub>✓ 無料 · ★ サブスクリプションが必要</sub>

**App Store でチェック**（iPhone アプリ内から購読）：[中国本土](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [インターナショナル](https://apps.apple.com/us/app/agent-hud/id6812113619)

## データを安全に保つ

- **あなたのコンピュータ上で読み取り**：エージェントがすでに保持している記録のみを読み取ります。使用履歴はローカルデータベースに保存されます。
- **各ベンダーからの読み取り**：クォータと残高の取得にはエージェントの既存サインインを使用します。読み取り時にモデルへメッセージを送信することはありません。
- **アップロード**：このソースコードからビルドした版は一切アップロードを行いません。

リリース版が iPhone や Apple Watch へ送信する内容と暗号化の仕組み：[あなたのデータ](docs/data.md)。

## コミュニティ

質問、アイデア、バグ報告は [Discord](https://discord.gg/cpTPDgWwXR)、[X (@Jazzen_Chen)](https://x.com/Jazzen_Chen)、WeChat グループ、または [issues](https://github.com/jazzenchen/agent-hud-open/issues) までお気軽にどうぞ。

WeChat でスキャンして **Agent Hud 交流 02** に参加できます。

<p><img src="docs/art/wechat-group.png" alt="Agent Hud 交流 02 WeChat グループの QR コード" width="220"></p>

2026 年 12 月 31 日（中国時間）まで有効です。期限切れや満員の場合は Discord でお声がけください。

## さらに詳しく

[今後の予定](docs/roadmap.md) · [よくある質問](docs/common-questions.md) · [ソースからビルド](docs/build-from-source.md) · [ドキュメント](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [WeChat グループ](#コミュニティ) · [Apache-2.0](LICENSE)

## Star History

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
