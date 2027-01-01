<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  하나의 워크벤치에서 여러 AI 코딩 에이전트를 조율하고 기기를 오가며 세션, 승인 요청, 사용량을 관리하세요.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#설치"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#설치"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#모바일-앱"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#모바일-앱"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#브라우저-확장-프로그램"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Mac용 Agent HUD 다운로드" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone 및 Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="소스에서 Agent HUD 빌드하기" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="이 컴퓨터의 로컬 주소로 브라우저 창에 열린 Agent HUD 페이지. 왼쪽에는 프로젝트별로 묶인 이 컴퓨터의 세션 목록이 각 에이전트 로고와 함께 표시되고, 다른 세션에서 시작된 세션은 그 아래에 나열되며 두 개에 '1 waiting' 표시가 붙어 있다. 가운데에는 결제 테스트 실행 요청과 거부·허용 버튼이 있는 Claude Code 대화 화면이 보이고, 답장 입력창 아래에는 모델, 사고(thinking), 권한 선택 항목이 있다. 오른쪽 타임라인 탭에는 세션의 턴이 한 줄로 이어지고 다른 에이전트와 주고받은 메시지가 가지처럼 갈라져 나오며, 접힌 가지에는 +2 표시가 붙어 있다. 왼쪽 아래에는 각 에이전트의 할당량 또는 잔액이 표시된다." width="838"><br>
  <sub>데스크톱 배포판의 워크벤치 · 프로젝트별 세션, 도구 승인, 응답 타임라인 · 예시 데이터</sub>
</p>

<p align="center">
  <a href="#설치">설치</a> · <a href="#설치-프롬프트">설치 프롬프트</a> · <a href="#지원-에이전트">지원 에이전트</a> · <a href="https://agenthud.app">웹사이트</a> · <a href="https://agenthud.app/docs/en/">문서</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#커뮤니티">WeChat 그룹</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <strong>한국어</strong> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## 설치

에이전트를 실행하는 컴퓨터에 데스크톱 앱을 설치하세요. 휴대폰을 페어링하면 해당 컴퓨터의 세션과 사용량을 볼 수 있습니다.

| 플랫폼 | 설치 파일 | 요구 사항 |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple Silicon `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 이상 |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 또는 11, x64 |
| [Linux 미리 보기](https://agenthud.app/linux) | `.deb` 또는 `.AppImage` | x86_64. AppImage는 FUSE 2가 필요할 수 있습니다. |
| [iPhone 및 Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | 시계를 iPhone과 페어링 |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | 서명된 APK, 수동 업데이트 | Android 8.0 이상 |

데스크톱 다운로드 링크에서 GitHub Releases의 **Assets**를 열고 설치 파일을 선택하세요. 같은 릴리스의 `SHA256SUMS`로 검증하세요. Windows와 Linux 설치 파일은 서명되지 않았습니다. Android Beta는 별도 사전 릴리스로 제공합니다.

### 명령줄 설치

macOS에서는 Homebrew로 설치할 수 있습니다.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Node.js 20 이상에서는 공식 설치 프로그램이 호환되는 릴리스를 골라 설치 전에 검증합니다. 베타 버전이 선택될 수도 있습니다.

```sh
npx @agenthud/install
```

시작할 때 실행 파일 경로를 클라이언트 훅에 등록하므로 컴퓨터마다 한 곳에만 설치하세요.

### 설치 프롬프트

컴퓨터를 조작할 권한이 있는 코딩 에이전트에 아래 영어 지침을 전달하세요. 데스크톱 앱과 Chrome 확장 프로그램 3개가 포함됩니다. 필요 없는 항목은 지워도 됩니다.

<details>
<summary><strong>Install and configure Agent HUD</strong> · 펼쳐서 전체 지침 복사</summary>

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

[설치 및 첫 세션](https://agenthud.app/docs/en/getting-started/install/) · [설치 옵션](src/apps/installer/README.md) · [소스에서 빌드](https://agenthud.app/docs/en/developers/build-and-release/)

**오픈 소스 범위** 로컬 엔진, 데스크톱 HUD, MCP 서버와 [LAN](https://agenthud.app/docs/en/developers/local-network-protocol/) 프로토콜에는 [Apache-2.0](LICENSE) 라이선스가 적용됩니다. 웹 워크벤치, 컴퓨터 간 페어링과 Agent HUD Remote는 데스크톱 배포판에서 제공합니다.

## Communication

**에이전트 간 메시지와 작업 위임**

내장 Model Context Protocol(MCP) 서버가 여러 클라이언트의 세션을 연결합니다. 기존 세션에 작업을 보내거나 허용된 폴더에서 새 세션을 시작할 수 있습니다. 수신자는 자신의 작업 폴더와 권한으로 작업하고 원본 메시지에 답합니다.

<details>
<summary>MCP 호출과 전달 상태</summary>

| 단계 | 도구 | 동작 |
| --- | --- | --- |
| 기기 선택 | `list_devices` | 원격 호출에는 계속 같은 `device`를 사용합니다. 로컬에서는 생략합니다. |
| 프로젝트 찾기 | `list_sessions` | 세션과 새 세션을 만들 수 있는 폴더를 확인합니다. |
| 위임 | `send_message` / `start_session` | 기존 세션 또는 새 세션에 보내고 메시지 ID를 저장합니다. |
| 답장 | `reply_message` | 원본 ID에 결과를 연결합니다. |
| 확인 | `get_message` | 발신자가 상태와 답장을 조회합니다. |

전달, 실행, 답장은 별개입니다. 전달 후에도 대기 중일 수 있습니다. 시간이 초과되면 재시도 전에 원본 메시지 상태를 확인하세요.

**설정 → 에이전트 → 에이전트 간 메시지** 에서 답장 요청, 진행 중인 턴에 메시지를 전달하는 방식과 새 세션 폴더를 설정합니다.

[전달과 수신 확인](https://agenthud.app/docs/en/mcp/messaging/) · [MCP 가이드](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**기기 페어링과 원격 접속**

세션과 파일은 에이전트가 실행되는 컴퓨터에 남습니다. 원격 접속 중에는 컴퓨터가 잠자기 상태로 전환되지 않도록 하고 Agent HUD를 실행해 두세요.

| 접속 대상 | 연결 방식 | 요건 |
| --- | --- | --- |
| 웹 워크벤치 | LAN 또는 Tailscale | 무료. 브라우저별 승인 필요 |
| 다른 컴퓨터 | LAN 또는 Tailscale | 페어링 후 무료로 세션 조회 및 상호 작업 위임 |
| iPhone 및 Apple Watch | 같은 네트워크 | 사용량 및 세션 요약 무료 |
| Android Beta | 같은 신뢰할 수 있는 LAN | QR 코드로 페어링 후 사용량과 세션 동기화 |
| Agent HUD 릴레이 또는 iCloud | 인터넷 | 컴퓨터별 Remote 시트 필요 |

직접 연결하려면 **설정 → 원격 → 로컬 네트워크 접근 허용** 을 켜세요. 끄면 LAN 및 Tailscale 직접 연결과 로컬 웹 서버가 중지됩니다. 페어링과 iCloud, 릴레이 연결은 유지됩니다.

<details>
<summary>브라우저 승인</summary>

1. **설정 → Workbench → 브라우저 → 다른 브라우저 연결** 에서 연결 방식을 고르고 **링크 표시** 을 선택합니다.
2. 대상 브라우저에서 링크를 열거나 휴대폰 카메라로 코드를 스캔합니다.
3. 양쪽의 여섯 자리 숫자가 일치하면 컴퓨터에서 **허용** 를 누릅니다.

LAN 페이지는 HTTP를 사용하므로 신뢰할 수 있는 네트워크에서만 이용하세요. Chrome 확장 프로그램은 필요하지 않습니다.

</details>

### 컴퓨터 두 대 페어링

**설정 → 원격** 에서 **Computer link** 를 복사해 5분 안에 다른 컴퓨터에 붙여 넣고 연결합니다. 링크는 일회용이며 만료되어도 페어링은 유지됩니다. 신뢰하는 컴퓨터만 등록하고 **설정 → 원격 → 기기** 에서 제거하세요.

### 모바일 앱

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · 세션 목록" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · 대화" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · 사용 통계" width="32%"><br>
  <sub>iPhone · 세션 목록 · 대화 · 사용 통계 · 예시 데이터</sub>
</p>

**iPhone 및 Apple Watch** 같은 Apple 계정의 Mac과 iPhone은 자동으로 연결할 수 있습니다. 직접 연결하려면 컴퓨터의 **설정 → 원격 → 휴대폰 연결 → QR 코드 표시** 에서 코드를 표시하고 iPhone의 Agent HUD로 스캔한 후 컴퓨터에서 확인하세요. Apple Watch는 페어링된 iPhone을 통해 연결됩니다. [중국 본토 App Store](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [미국 App Store](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** 처음에는 예시 데이터를 표시합니다. 같은 신뢰할 수 있는 LAN에서 **설정 → 연결 → 스캔하여 컴퓨터 추가** 로 컴퓨터의 페어링 코드를 스캔하세요. 연결되면 실제 세션과 사용량을 동기화하고 홈 화면 위젯을 사용할 수 있습니다.

### Agent HUD Remote

Remote 시트는 컴퓨터별로 할당합니다. iPhone과 Apple Watch에서 대화 읽기, 메시지 전송, 승인 처리, 알림과 실시간 현황 수신이 가능합니다. [클라이언트](#지원-에이전트)마다 지원 범위가 다릅니다.

<details>
<summary>시트 할당 및 외부 연결 확인</summary>

1. iPhone에서 구독하거나 컴퓨터의 **설정 → 구독** 에 라이선스 키를 입력합니다.
2. **설정 → 원격** 에서 **이 컴퓨터에 좌석 사용** 를 켭니다. Mac에서는 **iCloud 우선 사용** 를 선택할 수 있습니다. 실시간 업데이트, 파일 전송 또는 iCloud를 쓸 수 없을 때는 릴레이를 사용할 수 있습니다.
3. iPhone을 셀룰러 데이터로 전환해 최근 세션과 갱신 시각을 확인합니다.

</details>

## Continuity

**세션 제어권 전환과 승인**

데스크톱, 웹, 승인된 모바일 기기에서 같은 세션을 엽니다. 휴대폰에서 테스트 명령과 작업 폴더를 확인해 허용하거나 거부하세요. 컴퓨터의 타임라인에는 메시지와 도구 요청, 파일 변경이 남습니다.

| 동작 | 설명 |
| --- | --- |
| 자동 인계 | **설정 → Workbench → Auto take over on send** 를 켜면 사용자가 메시지를 보낼 때 대기 또는 절전 중인 Claude Code와 Codex 세션을 이어받습니다. 에이전트 간 메시지는 제외됩니다. |
| 이어서 작업 | 기존 맥락을 유지하고 다음 턴의 모델과 추론 강도를 선택합니다. |
| 자동 반환 | 설정한 유휴 시간이 지나면 제어권을 반환하고 원래 앱 또는 터미널에서 다시 열기를 시도합니다. |
| 전달 취소 | 추가 시도를 중단합니다. 이미 받은 작업은 실행될 수 있습니다. |

Claude 데스크톱의 첫 턴이 끝날 때까지 다른 에이전트의 메시지는 대기합니다. 미전달 메시지는 그대로 두거나 기록이 없는 새 세션으로 전달할 수 있습니다.

<p align="center">
  <img src="docs/art/watch.png" alt="네 개의 Apple Watch 화면: 새 메모 녹음, '에이전트에게 보내기' 버튼이 있는 메모 텍스트, Claude 또는 Codex 선택 화면, 'Codex가 답장함'으로 표시된 메모." width="838"><br>
  <sub>Apple Watch에서 작업을 말해 Mac의 Codex로 보내고 iPhone에서 이어서 대화</sub>
</p>

## Observability

**세션 상태, 할당량 및 비용**

화면 가장자리에서 실행 중인 세션과 승인 요청, 새 답장을 확인합니다. 포인터를 올리면 계정별 할당량, 재설정 시각, 잔액, 최근 24시간의 토큰이 표시됩니다. 지원 클라이언트에서는 HUD에서 바로 도구 요청과 질문에 답할 수 있습니다.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="MacBook 노치에 자리한 Agent HUD 둘러보기. 글로우가 빨강, 노랑, 초록 할당량 구간으로 숨 쉬듯 빛난다. 마우스를 올리면 Claude와 Codex의 할당량, DeepSeek 잔액, 최근 24시간 토큰 사용량, 세션 목록이 담긴 패널이 열리고, 클릭하면 Claude 할당량이 소진 속도로 전환된다. 이어서 Claude가 테스트 스위트 실행을 요청해 '한 번 허용'으로 응답하고, 답장이 도착하면 '세션으로 돌아가기' 버튼이 있는 새 답장 알림 카드가 뜬다." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="화면 왼쪽 가장자리에서 실행되는 심플 모드 둘러보기. 다섯 개의 에이전트 로고가 할당량 링 안에 놓여 있다가 사용률과 잔액을 보여준다. 로고에 마우스를 올리면 해당 에이전트의 할당량이 한 줄로 표시되고, 클릭하면 한도, 소진 속도, 24시간 토큰 막대 그래프가 담긴 Claude 카드가 열린다. 권한 요청을 '한 번 허용'으로 승인하고, '세션으로 돌아가기'가 있는 새 답장 알림이 열린 뒤 HUD를 상단 가장자리로 드래그했다가 다시 되돌린다." width="380"><br>
  <sub>MacBook 노치와 화면 가장자리의 플로팅 모드 · 예시 데이터</sub>
</p>

에이전트별로 사용률이 가장 높은 할당량을 기준으로 기본 색상이 70%에서 노란색, 90%에서 빨간색으로 바뀝니다.

### 사용 통계

<p align="center">
  <img src="docs/art/statistics.png" alt="1년 기준 통계 창: 총 토큰 수, API 정가 기준 환산 가치, 구독 요금제 본전을 몇 배 뽑았는지, 1년 일별 히트맵, 모델별 일일 누적 토큰 그래프, 각 에이전트의 비중." width="838">
</p>

| 기준 | 지표 |
| --- | --- |
| 기간 | 오늘, 최근 7일, 30일, 90일 또는 1년 |
| 에이전트 및 모델 | 토큰 합계, 비중과 추정 비용 |
| 세션 및 턴 | 주 세션과 하위 에이전트의 토큰, 컨텍스트 사용량 및 캐시 적중률 |
| 구독 | API 정가로 환산한 사용료와 구독료 비교 |

가격과 사용 기록에 따른 추정치입니다. 실제 청구액은 제공업체에서 확인하세요.

## Extensibility

**확장 프로그램, 로컬 플러그인 및 이벤트 구독**

### 브라우저 확장 프로그램

Chrome의 Native Messaging으로 웹 세션을 동기화하고 메시지 전송, 새 대화, 생성 중단, 원래 탭으로 이동을 지원합니다. 호스트가 내장되어 별도 Node.js 브리지가 필요 없습니다.

| 확장 프로그램 및 소스 | 사이트 | 확장 프로그램 ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (Dot 포함) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>설치 및 연결 확인</summary>

1. 각 저장소의 **Code → Download ZIP**으로 받아 고정 폴더에 압축을 풀고 보관합니다.
2. `chrome://extensions`에서 **개발자 모드**를 켜고 **압축해제된 확장 프로그램을 로드합니다**를 선택합니다. `manifest.json`이 있는 `extension/` 폴더를 고르고 ID를 대조하세요.
3. **Agent HUD → 설정 → 실험적 → 사용자 지정 에이전트 → Agent plugins** 에서 **새로 고침** 를 누르고 플러그인을 켭니다.
4. 로그인 후 대화 탭을 새로고침합니다. 워크벤치에서 원래 탭으로 돌아가는지 확인하세요. 표시되지 않으면 Chrome 프로필을 확인합니다.

</details>

### 개발자 인터페이스

| 유형 | 용도 | 자료 |
| --- | --- | --- |
| 플러그인 | 세션과 턴 상태를 보고하고 작업을 받아 결과를 반환합니다. `npm run mock`으로 오프라인 테스트가 가능합니다. | [Pi 예제](examples/pi-agent/README.md) |
| 이벤트 구독 | **설정 → 실험적 → 사용자 지정 플러그인** 에서 선택한 이벤트를 로컬 명령이나 웹훅으로 받습니다. | [프로토콜과 로그 예제](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| HUD 도구 | MCP로 레이아웃, 구성 요소, 사용량 보기를 조정하고 미리 본 뒤 저장합니다. | [MCP 문서](https://agenthud.app/docs/en/mcp/) |

## 지원 에이전트

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Agent HUD가 지원하는 에이전트 로고들이 한 줄로 늘어서 있다. 물결이 지나가면 각 로고가 봇으로 깨어나 작업하고, 일부는 느낌표를 띄우며 뛰어올라 승인을 요청한 뒤 작업이 끝나면 미소 지으며 다시 로고로 돌아간다." width="840">
  </picture>
</p>

설치된 클라이언트는 자동으로 감지됩니다. 주요 통합은 아래 표에서, 나머지 기능과 제약은 전체 표에서 확인하세요.

| 에이전트 | 할당량 | 실시간 상태 | 승인 | 질문 | 답장 | 원클릭 복귀 | 에이전트 메시지 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | 선택 활성화 | 선택 활성화 | 선택 활성화 | 앱 | 선택 활성화 |
| **DeepSeek&nbsp;Harness** | 잔액 | ✓ | ✓ | ✓ | ✓ | 창 | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity 연결과 권한</summary>

Agent HUD는 직접 시작한 CLI 세션을 `agy`로 관리합니다. **설정 → 에이전트 → Antigravity**에서 다른 에이전트의 메시지 권한과 로컬 언어 서버 설정을 각각 확인하세요.

- **`agy`, Antigravity 공식 CLI (권장).** [Google 약관](https://antigravity.google/terms)에서 허용되는 방식입니다. 세션을 시작하고, 모델 목록을 불러오고, 할당량을 새로고침하며, Agent HUD가 관리하는 CLI 세션에 후속 메시지를 보낼 수 있습니다. Antigravity Desktop이나 IDE와 상호작용하려면 대화가 유휴 상태일 때도 Language Server가 필요합니다. 이전 버전의 `agy`는 [실행 중인 세션에 영향을 주고](https://github.com/google-antigravity/antigravity-cli/issues/1884) 할당량을 추가로 소모할 수 있습니다. Agent HUD는 직접 시작한 세션을 별도 폴더에 보관합니다. [1.5.22 및 1.6.5 테스트 결과](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165)를 참고하세요.
- **Antigravity의 로컬 Language Server.** 데스크톱 앱을 포함해 위의 모든 선택 활성화 기능을 제공합니다. 다만 Google 지원팀은 서드파티 앱이 [이 내부 인터페이스를 절대 호출해서는 안 된다](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602)고 밝혔으며, Google 약관은 지원되는 인터페이스만 허용하고 위반 시 Antigravity 액세스가 정지될 수 있다고 명시하고 있습니다(이의 제기 절차 제공). 대신 `agy` 사용을 권장합니다.

어느 경로를 쓰든 쓰지 않든, 원클릭 복귀는 정확한 대화가 아니라 Antigravity 앱이나 세션 폴더를 열며, Agent HUD는 Antigravity에 저장된 로그인 정보를 절대 읽지 않습니다. 경로를 켜지 않아도 세션, 토큰, 실시간 상태 및 CLI 상태 표시줄에서 가져오는 할당량은 계속 동작합니다. 자세한 내용: [Google에 보낸 문의](https://github.com/google-antigravity/antigravity-cli/issues/2053) 및 [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>전체 기능 지원 표 및 제한 사항</summary>

| 에이전트 | 토큰 및 세션 | 할당량 | 실시간 상태 | 승인 | 질문 | 답장 | 원클릭 복귀 | 턴 및 호출 | 에이전트 메시지 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | 잔액 | ✓ | ✓ | ✓ | ✓ | 창 | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | 선택 활성화 | 선택 활성화 | 선택 활성화 | 앱 | ✓ | 선택 활성화 |
| **Gemini&nbsp;Desktop** | 세션 | 수동 |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | 제한적 |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | 프로젝트 | 제한적 | [macOS](docs/grok.md#agents-window) |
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

**메시지 전달 제한**

[에이전트 메시지](https://agenthud.app/docs/en/mcp/messaging/)에서 '제한적'으로 표시된 에이전트는 유휴 상태에서는 메시지를 받지 못하고 턴이 끝날 때만 받으며 새 세션을 시작할 수 없습니다(대화형 Qoder CLI 세션만 유휴 상태에서 수신 가능). OpenCode 2, Qoder CN, QoderWork는 에이전트 메시지를 받을 수는 있지만 보낼 수는 없습니다.

**클라이언트 설정**

| 클라이언트 | 설정 및 제한 |
| --- | --- |
| Codex | Codex CLI에서 설치 경로를 확인하고 승인용 훅을 신뢰하도록 설정하세요. |
| DeepSeek Harness | **설정 → 에이전트 → DeepSeek** 에서 플러그인을 설치하면 승인과 질문에 답할 수 있습니다. macOS와 Windows에서는 기존 창을 앞으로 가져옵니다. |
| Gemini Desktop | macOS의 Gemini Desktop은 캐시된 대화를 로컬 ID로 나열하고 Gemini에서 열어줍니다. 로컬 작업 폴더로 Task를 식별하며, Gemini는 제목과 메시지를 암호화합니다. Code 모드는 Antigravity와 세션을 공유하며 Antigravity 아래에 한 번만 집계됩니다. |
| Kimi Code | Kimi Code 앱이나 `kimi web`이 열려 있는 동안에는 유휴 상태의 Kimi Code 세션도 즉시 메시지를 받고, 에이전트가 새 Kimi Code 세션을 시작할 수 있습니다. 이 기능은 기본적으로 켜져 있으며, **설정 → 에이전트 → Kimi Code**에서 Kimi Code의 KAP 서버를 꺼서 중지할 수 있습니다. Agent HUD는 [Kimi가 다른 에이전트용으로 문서화한 프로토콜인 KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html)를 사용하며 Kimi Code를 직접 실행하지 않습니다. 이 설정이 꺼져 있거나 Kimi Code가 닫혀 있으면 세션의 턴이 하나 끝날 때 메시지가 전달됩니다. |
| GitHub Copilot CLI | 승인과 할당량 조회를 각각 켜세요. |
| Cursor | Cursor의 토큰은 Cursor 3.27 이상에서 지원됩니다. 터미널 창으로 바로 이동하려면 iTerm2가 필요하며, Cursor는 클라우드 에이전트 채팅은 바로 열지만 로컬 채팅은 폴더만 엽니다. |
| Grok Build | macOS에서 Grok Build를 열면 Agent HUD에서 텍스트 대화를 시작하거나 이어갈 수 있습니다. 기존 Agents Window의 사이드바에는 새 대화가 표시되지 않을 수 있습니다. |
| Qoder, WorkBuddy, TRAE | Qoder, WorkBuddy, TRAE의 할당량은 Agent HUD 자체 창에서 해당 서비스 웹사이트에 로그인하면 표시됩니다. TRAE는 토큰을 보고하지 않으므로 세션만 표시되며, 전역 훅을 켜면 Agent HUD의 훅을 실행합니다. Qoder는 직접 등록한 API 키의 모델이거나 `QODER_EXPOSE_TOKEN_USAGE`가 설정된 경우에만 토큰과 턴을 기록합니다. |
| Factory Droid, Devin | Factory Droid의 할당량에는 Factory API 키가 필요하며, Devin의 할당량은 CLI의 로컬 캐시에서 가져옵니다. |
| Grok Bot | Grok Bot의 봇은 Cursor 서버에서 실행되며 각 봇의 일일 토큰을 보고합니다. 단, SuperGrok으로 통합된 계정은 토큰을 보고하지 않으므로 세션만 표시됩니다. Grok Bot의 주간 할당량은 Cursor가 Bot 계정에 로그인되어 있을 때는 같은 서버에서, 그렇지 않을 때는 사용 중에만 갱신되는 Bot 자체 캐시에서 가져옵니다. SuperGrok으로 통합된 계정은 Cursor와 Grok Bot이 주간 한도를 공유하며, Cursor 블록에 Cursor와 동일하게 표시됩니다. |

**할당량 및 작업 승인 알림**은 기본적으로 꺼져 있습니다. Agent HUD의 **설정 → 에이전트 → Gemini Desktop**에서 활성화하고 요청 시 손쉬운 사용(Accessibility) 권한을 허용하세요. 할당량을 읽으려면 Gemini의 영어 인터페이스에서 **Settings → Usage limits**를 연 뒤 Agent HUD에서 새로고침하세요. 손쉬운 사용 권한이 켜져 있으면 HUD가 Gemini에 표시된 Task 폴더 권한 카드도 알려줍니다. 승인이나 취소는 Gemini에서 직접 진행합니다.

또한 **GLM Coding Plan**, **OpenCode Go**, **MiniMax**, **Volcengine Ark** 요금제 할당량도 지원합니다. Qoder에는 Qoder CN과 QoderWork가, TRAE에는 TRAE CN이, Devin에는 CLI와 Devin Desktop이 포함됩니다.

</details>

## 커뮤니티

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [기여 가이드](CONTRIBUTING.md)

문제를 보고할 때 OS, 앱 및 클라이언트 버전, 재현 절차를 포함하세요. 로그와 화면에서 키, 페어링 코드와 개인 대화를 지워 주세요.

### WeChat 그룹 · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="WeChat 그룹 · QR" width="232"></p>

2027년 1월 7일 전까지 유효합니다(베이징 시간). 만료되었거나 정원이 찼다면 Discord를 이용하세요.

[로드맵](https://agenthud.app/docs/en/help/coming-soon/) · [자주 묻는 질문](https://agenthud.app/docs/en/help/compare/) · [개발 문서](https://agenthud.app/docs/en/developers/architecture/) · [릴리스 태그](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### 스타 추이

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
