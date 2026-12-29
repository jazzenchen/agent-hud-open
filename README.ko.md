<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>AI 에이전트를 위한 하나의 워크벤치.</strong><br>
  화면 위에서. 스마트폰에서. 손목 위에서.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac용 Agent HUD 다운로드" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone 및 Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="소스에서 Agent HUD 빌드하기" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">웹사이트</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#커뮤니티">WeChat 그룹</a> · <a href="#지원-에이전트">지원 에이전트</a> · <a href="docs/README.md">문서</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <strong>한국어</strong> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="이 컴퓨터의 로컬 주소로 브라우저 창에 열린 Agent HUD 페이지. 왼쪽에는 프로젝트별로 묶인 이 컴퓨터의 세션 목록이 각 에이전트 로고와 함께 표시되고, 다른 세션에서 시작된 세션은 그 아래에 나열되며 두 개에 '1 waiting' 표시가 붙어 있다. 가운데에는 결제 테스트 실행 요청과 거부·허용 버튼이 있는 Claude Code 대화 화면이 보이고, 답장 입력창 아래에는 모델, 사고(thinking), 권한 선택 항목이 있다. 오른쪽 타임라인 탭에는 세션의 턴이 한 줄로 이어지고 다른 에이전트와 주고받은 메시지가 가지처럼 갈라져 나오며, 접힌 가지에는 +2 표시가 붙어 있다. 왼쪽 아래에는 각 에이전트의 할당량 또는 잔액이 표시된다." width="838"><br>
  <sub>내 컴퓨터에서 직접 제공하는 한 페이지에 모든 에이전트 세션을 모았습니다 · 샘플 데이터</sub>
</p>

에이전트는 사용자의 컴퓨터에서 일합니다. Agent HUD는 이들을 한곳에 모읍니다. 누가 작업 중이고 누가 기다리고 있는지 한눈에 보고, 대화를 이어가며, 다음 결정을 내리세요. 책상 앞에서도, 자리를 비운 뒤에도 마찬가지입니다.

## 설치

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac (Homebrew 사용)
npx @agenthud/install                            # Mac, Windows 또는 Linux (Node.js 사용)
```

또는 [릴리스](https://agenthud.app/mac)에서 직접 다운로드할 수 있습니다. Agent HUD가 유용했다면 Star를 눌러 다른 사람들도 찾을 수 있게 도와주세요.

## 어떤 브라우저에서든 열리는 하나의 워크벤치.

**모든 세션을 한곳에서.** [릴리스](https://agenthud.app/mac)는 위 화면을 사용자의 컴퓨터에서 직접 제공합니다. 현재 컴퓨터는 물론, 같은 네트워크에 연결된 스마트폰, 태블릿, 다른 컴퓨터에서도 열 수 있습니다.

- **대기 중인 세션 확인**: 모든 세션을 프로젝트별로 묶어 각 에이전트 아이콘과 함께 보여줍니다.
- **그 자리에서 승인**: 도구 호출을 허용하거나 거부하고, 질문에 답하거나 회신하고, 새 세션을 시작할 수 있습니다.
- **작업 흐름 추적**: 진행 중인 계획과 에이전트가 각 파일에서 변경한 내용을 그대로 따라갈 수 있습니다.

## 화면 위에서.

**에이전트 상태를 한눈에.** 화면 가장자리에서 누가 아직 작업 중인지, 누가 끝냈는지, 누가 당신을 기다리고 있는지 바로 알려줍니다.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="MacBook 노치에 자리한 Agent HUD 둘러보기. 글로우가 빨강, 노랑, 초록 할당량 구간으로 숨 쉬듯 빛난다. 마우스를 올리면 Claude와 Codex의 할당량, DeepSeek 잔액, 최근 24시간 토큰 사용량, 세션 목록이 담긴 패널이 열리고, 클릭하면 Claude 할당량이 소진 속도로 전환된다. 이어서 Claude가 테스트 스위트 실행을 요청해 '한 번 허용'으로 응답하고, 답장이 도착하면 '세션으로 돌아가기' 버튼이 있는 새 답장 알림 카드가 뜬다." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="화면 왼쪽 가장자리에서 실행되는 심플 모드 둘러보기. 다섯 개의 에이전트 로고가 할당량 링 안에 놓여 있다가 사용률과 잔액을 보여준다. 로고에 마우스를 올리면 해당 에이전트의 할당량이 한 줄로 표시되고, 클릭하면 한도, 소진 속도, 24시간 토큰 막대 그래프가 담긴 Claude 카드가 열린다. 권한 요청을 '한 번 허용'으로 승인하고, '세션으로 돌아가기'가 있는 새 답장 알림이 열린 뒤 HUD를 상단 가장자리로 드래그했다가 다시 되돌린다." width="380"><br>
  <sub>MacBook 노치의 노치 모드 · 화면 어느 가장자리든 붙는 심플 모드 · 샘플 데이터</sub>
</p>

- **글로우**: 가장 많이 사용한 할당량을 기준으로 에이전트마다 하나의 색상을 표시합니다. 기본은 초록, 70% 이상 사용 시 노랑, 90% 이상 사용 시 빨강입니다.
- **마우스 오버**: 초기화 시점이 포함된 할당량, 잔액, 최근 24시간 토큰 사용량, 세션 목록을 확인합니다.
- **요청 처리**: HUD에서 바로 승인, 거부, 답변을 처리하고 클릭 한 번으로 해당 세션으로 돌아갑니다.

## 스마트폰에서.

**결정이 필요할 때도 흐름을 놓치지 마세요.** iPhone에서 진행 상황을 확인하고, 답장을 읽고, 대화를 이어갈 수 있습니다. 오직 당신만 결정할 수 있는 순간에 에이전트가 멈추면 그 자리에서 바로 답할 수 있습니다.

<p align="center">
  <img src="docs/art/phone.png" alt="iPhone의 Agent HUD 화면. 홈: Claude의 주간 한도와 승인 대기 중인 요청. 세션: 오늘 사용한 토큰과 프로젝트별 세션 목록(다른 세션에서 시작된 세션은 그 아래에 표시). 대화, 타임라인, 작업, 변경 사항 탭과 대화 내 승인 요청이 표시된 세션 페이지." width="838">
</p>

## 손목 위에서.

**손목에서 시작해 iPhone에서 이어가세요.** 손목을 들어 아이디어를 말하면 집에 있는 Mac에서 바로 세션이 시작되고, 답장은 다시 워치로 돌아옵니다.

<p align="center">
  <img src="docs/art/watch.png" alt="네 개의 Apple Watch 화면: 새 메모 녹음, '에이전트에게 보내기' 버튼이 있는 메모 텍스트, Claude 또는 Codex 선택 화면, 'Codex가 답장함'으로 표시된 메모." width="838"><br>
  <sub>Apple Watch에 말한 메모가 Mac의 Codex 세션이 됩니다 · 집 밖에서 iPhone과 Apple Watch를 사용하려면 <a href="#agent-hud-remote">Agent HUD Remote</a>가 필요합니다</sub>
</p>

## 에이전트끼리 대화하게 하세요.

**대화 이어가기.** Agent HUD가 호환되는 Claude Code 또는 Codex 세션을 관리할 때, 다음 턴에 사용할 모델과 추론 강도(reasoning effort)를 선택할 수 있습니다. **원래 클라이언트로 넘기기**는 원래 클라이언트를 다시 열려고 시도합니다. Claude Desktop이 첫 메시지를 기다리고 있다면, 대기열에 들어간 에이전트 메시지는 그 첫 턴 뒤에 전달됩니다.

**당신을 기다리는 메시지.** 원래 세션에 메시지를 대기열로 넣거나, 대화 내용을 보거나, 이전 기록 없이 새 세션으로 보낼 수 있습니다. **전송 취소**를 누르면 Agent HUD의 추가 전달 시도가 중단됩니다. 이미 클라이언트가 수락한 메시지는 계속 실행될 수 있습니다.

**에이전트도 Agent HUD를 사용합니다.** 내장 MCP 서버를 통해 Claude Code가 Codex 세션에 변경 사항 리뷰를 요청하고 답장을 받아오거나, 새 세션을 열어 작업을 넘길 수 있습니다.

- **대화 전체가 아닌 메시지만 전달**: 에이전트가 작성한 내용만 넘어갑니다. 프로젝트 자체가 공유 컨텍스트입니다.
- **나만의 UI 만들기**: HUD가 어떤 모습이었으면 하는지 에이전트에게 말하고, 미리보기를 확인한 뒤 **저장**으로 적용하세요.

[에이전트 간 메시지 주고받기](https://agenthud.app/docs/en/mcp/messaging/)

## 지원 에이전트

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD가 지원하는 에이전트 로고들이 한 줄로 늘어서 있다. 물결이 지나가면 각 로고가 봇으로 깨어나 작업하고, 일부는 느낌표를 띄우며 뛰어올라 승인을 요청한 뒤 작업이 끝나면 미소 지으며 다시 로고로 돌아간다." width="840">
  </picture>
</p>

추적하고 싶은 에이전트를 설치하고 로그인하기만 하면 Agent HUD가 자동으로 찾아냅니다. 아래 네 가지 에이전트는 모든 기능을 지원합니다.

| 에이전트 | 할당량 | 실시간 상태 | 승인 | 질문 | 답장 | 원클릭 복귀 | 에이전트 메시지 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 선택 활성화 | 선택 활성화 | 선택 활성화 | 앱 | 선택 활성화 |
| **DeepSeek&nbsp;Harness** | 잔액 | ✓ | ✓ | ✓ | ✓ | 창 | ✓ |

**알려진 문제: Antigravity.** 위 표의 '선택 활성화' 기능은 기본적으로 꺼져 있습니다. Agent HUD는 Antigravity와 두 가지 방식으로 연동할 수 있으며, 위험 요소를 확인한 뒤 **설정 → 에이전트 → Antigravity → 경로**에서 직접 하나를 켜서 사용할 수 있습니다. 선택은 전적으로 사용자의 몫입니다.

- **`agy`, Antigravity 공식 CLI (권장).** [Google 약관](https://antigravity.google/terms)에서 허용되는 방식입니다. 세션을 시작하고, 모델 목록을 불러오고, 할당량을 새로고침하며, Agent HUD가 관리하는 CLI 세션에 후속 메시지를 보낼 수 있습니다. Antigravity Desktop이나 IDE와 상호작용하려면 대화가 유휴 상태일 때도 Language Server가 필요합니다. `agy`에는 알려진 버그가 있습니다. 1.5.17 이후 버전에서는 새로 시작한 `agy`가 다른 `agy`가 실행 중인 대화를 가로채는 문제가 발생하며([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), 이로 인해 작업이 방해받고 할당량이 크게 소모될 수 있습니다. 1.5.18 및 1.5.21에서 재현되었고 외부에서 막을 방법을 찾지 못했으므로, 다른 Antigravity CLI 세션이 실행 중이지 않을 때만 이 경로를 사용하는 것을 권장합니다.
- **Antigravity의 로컬 Language Server.** 데스크톱 앱을 포함해 위의 모든 선택 활성화 기능을 제공합니다. 다만 Google 지원팀은 서드파티 앱이 [이 내부 인터페이스를 절대 호출해서는 안 된다](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)고 밝혔으며, Google 약관은 지원되는 인터페이스만 허용하고 위반 시 Antigravity 액세스가 정지될 수 있다고 명시하고 있습니다(이의 제기 절차 제공). 대신 `agy` 사용을 권장합니다.

어느 경로를 쓰든 쓰지 않든, 원클릭 복귀는 정확한 대화가 아니라 Antigravity 앱이나 세션 폴더를 열며, Agent HUD는 Antigravity에 저장된 로그인 정보를 절대 읽지 않습니다. 경로를 켜지 않아도 세션, 토큰, 실시간 상태 및 CLI 상태 표시줄에서 가져오는 할당량은 계속 동작합니다. 단, 상태 표시줄을 설치할 수 없는 Windows에서는 할당량 확인을 위해 두 경로 중 하나가 필요합니다. 자세한 내용: [Google에 보낸 문의](https://github.com/google-antigravity/antigravity-cli/issues/2053) 및 [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>그 외 25개 에이전트와 각 지원 기능</strong></summary>

| 에이전트 | 토큰 및 세션 | 할당량 | 실시간 상태 | 승인 | 질문 | 답장 | 원클릭 복귀 | 턴 및 호출 | 에이전트 메시지 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 잔액 | ✓ | ✓ | ✓ | ✓ | 창 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 선택 활성화 | 선택 활성화 | 선택 활성화 | 앱 | ✓ | 선택 활성화 |
| **Gemini&nbsp;Desktop** | 세션 | 수동 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 제한적 |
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
| **TRAE** | 세션 | ✓ | ✓ |  |  | ✓ |  |  | 제한적 |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | 제한적 |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | 제한적 |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | 제한적 |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

macOS의 Gemini Desktop은 캐시된 대화를 로컬 ID로 나열하고 Gemini에서 열어줍니다. 로컬 작업 폴더로 Task를 식별하며, Gemini는 제목과 메시지를 암호화합니다. **할당량 및 작업 승인 알림**은 기본적으로 꺼져 있습니다. Agent HUD의 **설정 → 에이전트 → Gemini Desktop**에서 활성화하고 요청 시 손쉬운 사용(Accessibility) 권한을 허용하세요. 할당량을 읽으려면 Gemini의 영어 인터페이스에서 **Settings → Usage limits**를 연 뒤 Agent HUD에서 새로고침하세요. Code 모드는 Antigravity와 세션을 공유하며 Antigravity 아래에 한 번만 집계됩니다. 손쉬운 사용 권한이 켜져 있으면 HUD가 Gemini에 표시된 Task 폴더 권한 카드도 알려줍니다. 승인이나 취소는 Gemini에서 직접 진행합니다.

**제한적** 메시징은 세션의 턴이 하나 끝날 때만 메시지가 전달된다는 뜻입니다. 유휴 상태인 세션은 사용자가 직접 다음 턴을 시작할 때까지 메시지를 받지 못합니다.

**Kimi**: Kimi Code 앱이나 `kimi web`이 열려 있는 동안에는 유휴 상태의 Kimi Code 세션도 즉시 메시지를 받고, 에이전트가 새 Kimi Code 세션을 시작할 수 있습니다. 이 기능은 기본적으로 켜져 있으며, **설정 → 에이전트 → Kimi Code**에서 Kimi Code의 KAP 서버를 꺼서 중지할 수 있습니다. Agent HUD는 [Kimi가 다른 에이전트용으로 문서화한 프로토콜인 KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)를 사용하며 Kimi Code를 직접 실행하지 않습니다. 이 설정이 꺼져 있거나 Kimi Code가 닫혀 있으면 세션의 턴이 하나 끝날 때 메시지가 전달됩니다.

또한 **GLM Coding Plan**, **OpenCode Go**, **MiniMax**, **Volcengine Ark** 요금제 할당량도 지원합니다. Qoder에는 Qoder CN과 QoderWork가, TRAE에는 TRAE CN이, Devin에는 CLI와 Devin Desktop이 포함됩니다. Codex CLI 승인은 Codex에서 해당 훅을 신뢰해야 하며(Codex 앱은 별도 설정 불필요), DeepSeek Harness의 승인과 질문에는 Agent HUD 플러그인(설정 → 에이전트 → DeepSeek)이 필요하고, Copilot의 승인과 할당량은 설정에서 각각 켤 수 있습니다. Qoder, WorkBuddy, TRAE의 할당량은 Agent HUD 자체 창에서 해당 서비스 웹사이트에 로그인하면 표시됩니다. TRAE는 토큰을 보고하지 않으므로 세션만 표시되며, 전역 훅을 켜면 Agent HUD의 훅을 실행합니다. Qoder는 직접 등록한 API 키의 모델이거나 `QODER_EXPOSE_TOKEN_USAGE`가 설정된 경우에만 토큰과 턴을 기록합니다. 터미널 창으로 바로 이동하려면 iTerm2가 필요하며, Cursor는 클라우드 에이전트 채팅은 바로 열지만 로컬 채팅은 폴더만 엽니다. DeepSeek Harness의 원클릭 복귀는 macOS와 Windows에서 세션 자체가 아니라 데스크톱 앱 창을 앞으로 가져오며, Windows 링크에는 추후 Harness가 지원할 때를 대비해 세션 정보가 이미 포함되어 있습니다. [에이전트 메시지](https://agenthud.app/docs/en/mcp/messaging/)에서 '제한적'으로 표시된 에이전트는 유휴 상태에서는 메시지를 받지 못하고 턴이 끝날 때만 받으며 새 세션을 시작할 수 없습니다(대화형 Qoder CLI 세션만 유휴 상태에서 수신 가능). OpenCode 2, Qoder CN, QoderWork는 에이전트 메시지를 받을 수는 있지만 보낼 수는 없습니다. Factory Droid의 할당량에는 Factory API 키가 필요하며, Devin의 할당량은 CLI의 로컬 캐시에서 가져옵니다. Cursor의 토큰은 Cursor 3.27 이상에서 지원됩니다. Grok Bot의 봇은 Cursor 서버에서 실행되며 각 봇의 일일 토큰을 보고합니다. 단, SuperGrok으로 통합된 계정은 토큰을 보고하지 않으므로 세션만 표시됩니다. Grok Bot의 주간 할당량은 Cursor가 Bot 계정에 로그인되어 있을 때는 같은 서버에서, 그렇지 않을 때는 사용 중에만 갱신되는 Bot 자체 캐시에서 가져옵니다. SuperGrok으로 통합된 계정은 Cursor와 Grok Bot이 주간 한도를 공유하며, Cursor 블록에 Cursor와 동일하게 표시됩니다.

</details>

## 토큰 사용량을 정확히 파악하세요.

**할당량은 얼마나 남았는지 알려줍니다. 토큰 사용량은 어디에 썼는지 보여줍니다.** 어떤 에이전트, 모델, 세션에서 얼마나 사용했고 시간에 따라 어떻게 변했는지 확인하세요.

<p align="center">
  <img src="docs/art/statistics.png" alt="1년 기준 통계 창: 총 토큰 수, API 정가 기준 환산 가치, 구독 요금제 본전을 몇 배 뽑았는지, 1년 일별 히트맵, 모델별 일일 누적 토큰 그래프, 각 에이전트의 비중." width="838">
</p>

| 항목 | 추적할 수 있는 내용 |
| --- | --- |
| **기간** | 오늘, 최근 7일·30일·90일 또는 1년. 모든 토큰 기록은 사용자의 컴퓨터에만 남습니다. |
| **에이전트와&nbsp;모델** | 각 에이전트의 비중, 토큰 수와 비용, 그리고 실제로 쓰인 모델 내역. |
| **세션과&nbsp;턴** | 서브 에이전트 사용량을 포함한 세션 토큰, 컨텍스트 점유율, 캐시 적중률. |
| **비용과&nbsp;요금제** | 정가 기준 추정치와 각 요금제의 사용량을 API 단가로 환산했을 때의 비용. |

## 가벼운 리소스 사용.

**HUD는 하루 종일 켜져 있으므로, 가벼움 자체가 경험의 일부입니다.** 주장이 아니라 실제 Mac 유휴 상태에서 측정한 수치입니다.

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>약 7%</h3>CPU 1개 코어 기준</td>
    <td align="center" width="33%"><h3>약 240 MB</h3>메모리</td>
    <td align="center" width="33%"><h3>약 0.1 Wh</h3>8시간 사용 기준</td>
  </tr>
</table>

Tauri 2로 제작되었습니다. Rust 코어, React 인터페이스, 각 운영체제에 맞춘 얇은 네이티브 레이어로 구성됩니다. 현재 macOS와 Windows를 지원하며, Linux는 프리뷰 상태입니다. [측정 방법](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**어디에 있든 내 에이전트와 함께.** 같은 네트워크에서는 ✓ 표시된 모든 기능이 무료입니다. Remote는 사용자의 개인 iCloud를 통해 어떤 네트워크로든 이를 확장하며, ★ 표시된 기능을 더해줍니다.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| 할당량, 잔액, 토큰 통계 및 세션 | ✓ | ✓ |
| 대화 내역 및 에이전트에게 메시지 보내기 | ★ | ★ |
| 도구 호출, 질문 및 계획 | ★ | ★ |
| 음성 메모로 새 세션 시작하기 | ★ | ★ |
| 알림 및 실시간 현황(Live Activities) | ★ | ★ |

<sub>✓ 무료 사용 · ★ 구독 필요</sub>

**App Store에서 확인하세요** (iPhone 앱 내 구매): [중국 본토](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [글로벌](https://apps.apple.com/us/app/agent-hud/id6812113619)

## 데이터는 안전하게 지켜집니다.

- **내 컴퓨터에서 읽기**: 에이전트들이 이미 저장해 둔 기록만 읽습니다. 사용 기록은 로컬 데이터베이스에 보관됩니다.
- **각 서비스에서 읽기**: 에이전트의 기존 로그인 정보를 이용해 할당량과 잔액만 조회합니다. 모델에 메시지를 보내지 않습니다.
- **외부 업로드**: 이 소스로 빌드한 버전은 아무것도 업로드하지 않습니다.

릴리스 버전이 iPhone과 Apple Watch로 전송하는 항목과 암호화 방식은 [데이터 안내](docs/data.md)에서 확인할 수 있습니다.

## 커뮤니티

질문, 아이디어, 버그 제보는 [Discord](https://discord.gg/cpTPDgWwXR), [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), WeChat 그룹 또는 [GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues)에서 언제든 환영합니다.

WeChat으로 스캔해 **Agent Hud 交流 02**에 참여하세요.

<p><img src="docs/art/wechat-group.png" alt="Agent Hud 交流 02 WeChat 그룹 QR 코드" width="220"></p>

2026년 12월 31일(중국 시간)까지 유효합니다. QR 코드가 만료되었거나 그룹 인원이 가득 찼다면 Discord로 연락해 주세요.

## 더 보기

[로드맵](docs/roadmap.md) · [자주 묻는 질문](docs/common-questions.md) · [소스에서 빌드하기](docs/build-from-source.md) · [문서](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [WeChat 그룹](#커뮤니티) · [Apache-2.0](LICENSE)

## Star History

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History 차트" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
