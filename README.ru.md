<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Координируйте работу ИИ-агентов в одном окне и управляйте сессиями, разрешениями и расходами с разных устройств.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#установка"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#установка"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#мобильные-приложения"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#мобильные-приложения"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#расширения-браузера"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Скачать Agent HUD для Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone и Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Собрать Agent HUD из исходного кода" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Страница Agent HUD в окне браузера по локальному адресу компьютера. Слева — сессии, сгруппированные по проектам, со значками агентов и пометками ожидающих запросов. По центру — диалог Claude Code с запросом на запуск тестов и кнопками Отклонить и Разрешить. Справа — вкладка Таймлайн с ветками сообщений между агентами. Внизу слева — квоты и балансы каждого агента." width="838"><br>
  <sub>Настольное приложение · Сессии по проектам, запросы инструментов и хронология ответов · Пример данных</sub>
</p>

<p align="center">
  <a href="#установка">Установка</a> · <a href="#промпт-для-установки">Промпт для установки</a> · <a href="#поддерживаемые-агенты">Поддерживаемые агенты</a> · <a href="https://agenthud.app">Сайт</a> · <a href="https://agenthud.app/docs/en/">Документация</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#сообщество">Группа WeChat</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <strong>Русский</strong> · <a href="README.ar.md">العربية</a>
</p>

## Установка

Установите Agent HUD на компьютер, где работают агенты. Подключите телефон для просмотра сессий и статистики.

| Платформа | Пакет | Требования |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Чип Apple `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 и новее |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 или 11, x64 |
| [Предварительная версия для Linux](https://agenthud.app/linux) | `.deb` или `.AppImage` | x86_64. Для AppImage может понадобиться FUSE 2. |
| [iPhone и Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Часы в паре с iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | Подписанный APK, обновление вручную | Android 8.0 и новее |

Ссылки для компьютеров ведут на GitHub Releases. Выберите пакет в **Assets** и сверьте контрольную сумму с `SHA256SUMS` того же выпуска. Пакеты Windows и Linux не подписаны. У Android Beta отдельная страница предварительного выпуска.

### Установка из командной строки

В macOS можно использовать Homebrew.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Официальный установщик для Node.js 20 и новее подбирает совместимую версию, включая бета-версии, и проверяет файл перед установкой.

```sh
npx @agenthud/install
```

Используйте один путь установки на каждом компьютере. При запуске Agent HUD записывает путь к своему исполняемому файлу в хуки клиентов.

### Промпт для установки

Передайте инструкцию на английском агенту с доступом к компьютеру. Она охватывает приложение и три расширения Chrome. Удалите из списка ненужные расширения.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Развернуть и скопировать промпт</summary>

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

[Первые шаги](https://agenthud.app/docs/en/getting-started/install/) · [Параметры установки](src/apps/installer/README.md) · [Сборка из исходников](https://agenthud.app/docs/en/developers/build-and-release/)

**Открытый код** · Лицензия [Apache-2.0](LICENSE) распространяется на локальный движок, настольный HUD, сервер MCP и [протокол локальной сети](https://agenthud.app/docs/en/developers/local-network-protocol/). Готовая сборка также включает веб-интерфейс, сопряжение компьютеров и Agent HUD Remote.

## Communication

**Сообщения и делегирование задач**

Встроенный сервер Model Context Protocol (MCP) связывает сессии разных клиентов. Агент может отправить задачу в существующую сессию или создать новую в разрешённой папке. Получатель работает в своём каталоге со своими правами и отвечает на исходное сообщение.

<details>
<summary>Вызовы MCP и статус доставки</summary>

| Этап | Инструмент | Действие |
| --- | --- | --- |
| Выбор компьютера | `list_devices` | Сохраняйте один `device` во всех удалённых вызовах. Локально он необязателен. |
| Поиск проекта | `list_sessions` | Проверьте сессии и доступные для запуска папки. |
| Делегирование | `send_message` / `start_session` | Отправьте задачу в существующую или новую сессию и сохраните ID сообщения. |
| Ответ | `reply_message` | Укажите ID исходного сообщения при отправке результата. |
| Проверка | `get_message` | Запросите статус и получите ответ. |

Доставка, выполнение и ответ отслеживаются отдельно. Доставленная задача может ждать в очереди. После тайм-аута проверьте статус сообщения перед повторной отправкой.

В **Настройки → Агенты → Сообщения между агентами** задайте требования к ответам, порядок передачи сообщений во время работы и папки для новых сессий.

[Доставка и подтверждение](https://agenthud.app/docs/en/mcp/messaging/) · [Руководство по MCP](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Сопряжение устройств и удалённый доступ**

Сессии и файлы остаются на компьютере с агентами. Оставьте Agent HUD запущенным и не переводите компьютер в спящий режим.

| Доступ | Подключение | Условия |
| --- | --- | --- |
| Веб-интерфейс | Локальная сеть или Tailscale | Бесплатно. Каждый браузер требует разрешения. |
| Два компьютера | Локальная сеть или Tailscale | После сопряжения оба могут бесплатно просматривать сессии и поручать задачи друг другу. |
| iPhone и Apple Watch | Одна сеть | Бесплатная сводка по расходу и сессиям |
| Android Beta | Общая доверенная сеть | Сопряжение по QR-коду и синхронизация сессий и расхода |
| Ретранслятор Agent HUD или iCloud | Интернет | Одно место Remote на компьютер |

Для прямого соединения включите **Настройки → Удалённо → Allow local network access**. Отключение остановит прямой доступ через локальную сеть и Tailscale и локальный веб-сервер. Сопряжения, iCloud и ретранслятор сохранятся.

<details>
<summary>Авторизация браузера</summary>

1. В **Настройки → Workbench → Browser → Connect another browser** выберите способ связи и нажмите **Show link**.
2. Откройте ссылку в нужном браузере или отсканируйте код камерой телефона.
3. Сверьте шесть цифр на обоих экранах. Если они совпадают, нажмите **Разрешить** на компьютере.

Локальная страница использует HTTP. Открывайте её только в доверенной сети. Расширения Chrome для этого не требуются.

</details>

### Сопряжение двух компьютеров

В **Настройки → Удалённо** скопируйте ссылку **Computer link**, вставьте её на втором компьютере и подключитесь в течение пяти минут. Ссылка одноразовая. По истечении срока сопряжение сохраняется. Подключайте только доверенные компьютеры. Удалить их можно в **Настройки → Удалённо → Устройства**.

### Мобильные приложения

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Сессии" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Переписка" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Статистика" width="32%"><br>
  <sub>iPhone · Сессии · Переписка · Статистика · Пример данных</sub>
</p>

**iPhone и Apple Watch** Mac и iPhone с одним Аккаунтом Apple могут подключаться автоматически. Для ручного сопряжения выберите **Настройки → Удалённо → Connect a phone → Show QR code**, отсканируйте код в Agent HUD на iPhone и подтвердите на компьютере. Часы используют связанный iPhone. [App Store (материковый Китай)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (США)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** Сначала приложение показывает примеры. В общей доверенной сети откройте **Settings → Connections → Scan to Add a Computer** и отсканируйте код сопряжения на компьютере. После подключения появятся текущие сессии и статистика. Доступны виджеты главного экрана.

### Agent HUD Remote

Место Remote назначается компьютеру. В зависимости от [клиента](#поддерживаемые-агенты) на iPhone и Apple Watch можно читать переписку, отправлять сообщения, обрабатывать запросы и получать уведомления и Live Activities.

<details>
<summary>Назначение места и проверка доступа</summary>

1. Оформите подписку на iPhone или введите ключ лицензии в **Настройки → Subscription** на компьютере.
2. В **Настройки → Удалённо** включите **Use a seat for this computer**. На Mac можно выбрать **Use iCloud first**. Обновления в реальном времени и файлы могут передаваться через ретранслятор. Он также доступен при сбоях iCloud.
3. Переключите iPhone на мобильную сеть и проверьте последние сессии и время обновления.

</details>

## Continuity

**Передача управления и согласование действий**

Откройте одну и ту же сессию на компьютере, в браузере или на авторизованном телефоне. Проверьте команду запуска теста и папку на телефоне, разрешите или отклоните запуск. На компьютере хронология покажет сообщения, запросы инструментов и изменения файлов.

| Действие | Результат |
| --- | --- |
| Автоперехват | При включённом **Настройки → Workbench → Auto take over on send** ваше сообщение передаёт Agent HUD управление простаивающей или спящей сессией Claude Code или Codex. Сообщения агентов этого не делают. |
| Продолжение | Контекст сохраняется. Для следующего хода можно выбрать модель и глубину рассуждений. |
| Возврат | После заданного времени простоя Agent HUD освобождает сессию и пытается открыть её в исходном приложении или терминале. |
| Отмена | Новые попытки доставки прекращаются. Уже принятая задача может выполниться. |

В Claude Desktop входящие сообщения агентов ждут окончания первого хода. Недоставленные сообщения можно оставить в очереди или переслать в новую сессию без прежней истории.

<p align="center">
  <img src="docs/art/watch.png" alt="Четыре экрана Apple Watch: запись голосовой заметки, отправка в Claude или Codex и уведомление об ответе Codex" width="838"><br>
  <sub>Продиктуйте задачу на Apple Watch, отправьте её Codex на Mac и продолжите на iPhone</sub>
</p>

## Observability

**Состояние сессий, квоты и стоимость**

На краю экрана видны активные сессии, запросы и ответы. Наведите указатель, чтобы увидеть квоты, время сброса, остатки и токены за 24 часа. Для совместимых клиентов можно прямо в HUD разрешать вызовы инструментов и отвечать на вопросы.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Демонстрация Agent HUD в режиме чёлки MacBook: подсветка квот (зелёный, жёлтый, красный), всплывающая панель с лимитами Claude и Codex, балансом DeepSeek, токенами за 24 часа и быстрым подтверждением запросов" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Демонстрация простого режима у левого края экрана: иконки пяти агентов в кольцах квот, скорость расхода, график токенов за 24 часа и перетаскивание HUD к любому краю экрана" width="380"><br>
  <sub>Вырез MacBook и плавающая панель у края экрана · Пример данных</sub>
</p>

Цвет агента определяется квотой с наибольшей долей расхода. По умолчанию при 70% он становится жёлтым, при 90% — красным.

### Статистика использования

<p align="center">
  <img src="docs/art/statistics.png" alt="Окно Статистики за год: общие токены, эквивалент по ценам API, окупаемость подписок, тепловая карта по дням, график по моделям и доли агентов" width="838">
</p>

| Разрез | Показатели |
| --- | --- |
| Период | Сегодня, последние 7, 30 или 90 дней либо год |
| Агент и модель | Число токенов, доля и оценка затрат |
| Сессии и ходы | Токены основной сессии и субагентов, заполнение контекста и попадания в кеш |
| Подписка | Сравнение платы за подписку с расходом по открытым тарифам API |

Оценка зависит от доступных тарифов и записей. Фактические списания указаны в счёте поставщика.

## Extensibility

**Расширения, локальные плагины и подписки на события**

### Расширения браузера

Через Native Messaging расширения Chrome синхронизируют веб-сессии, позволяют отправлять сообщения, начинать чаты, останавливать генерацию и возвращаться на вкладку. Хост уже встроен в приложение. Отдельный мост Node.js не нужен.

| Расширение и исходники | Сайт | ID расширения Chrome |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (включая Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Установка и проверка</summary>

1. В каждом репозитории выберите **Code → Download ZIP**. Распакуйте архив в постоянную папку.
2. На `chrome://extensions` включите **Режим разработчика** и выберите **Загрузить распакованное расширение**. Укажите папку `extension/` с `manifest.json` и сверьте ID.
3. В **Agent HUD → Настройки → Экспериментальное → Пользовательские агенты → Agent plugins** нажмите **Обновить** и включите плагин.
4. Войдите на сайт и обновите вкладку чата. Проверьте, что сессия открывает нужную вкладку. Если расширение не найдено, проверьте профиль Chrome.

</details>

### Интерфейсы разработчика

| Интерфейс | Назначение | Справка |
| --- | --- | --- |
| Плагины агентов | Сообщают состояние сессий и ходов, получают задачи и возвращают результаты. Локальный тест через `npm run mock`. | [Пример Pi](examples/pi-agent/README.md) |
| События | Выберите события в **Настройки → Экспериментальное → Пользовательские плагины** и обработайте их локальной командой или вебхуком. | [Протокол и пример журнала](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| Инструменты HUD | Настраивайте расположение, компоненты и статистику через MCP. Проверьте предпросмотр и сохраните изменения. | [Документация MCP](https://agenthud.app/docs/en/mcp/) |

## Поддерживаемые агенты

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Логотипы поддерживаемых агентов Agent HUD в один ряд с анимацией статусов работы и запросов подтверждения" width="840">
  </picture>
</p>

Agent HUD автоматически обнаруживает установленные клиенты. Ниже приведены основные интеграции. Разверните таблицу со всеми клиентами и ограничениями.

| Агент | Квота | Живой статус | Подтверждения | Вопросы | Ответы | Возврат в 1 клик | Сообщения агентов |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | По выбору | По выбору | По выбору | Приложение | По выбору |
| **DeepSeek&nbsp;Harness** | Баланс | ✓ | ✓ | ✓ | ✓ | Окно | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Подключения и разрешения Antigravity</summary>

Agent HUD использует `agy` для собственных сессий CLI. В разделе **Настройки → Агенты → Antigravity** отдельно настраиваются сообщения от других агентов и доступ к локальному языковому серверу.

- **`agy`, CLI Antigravity (рекомендуется).** Разрешён [условиями Google](https://antigravity.google/terms). Позволяет запускать сессии, получать список моделей, обновлять квоту и отправлять уточнения в CLI-сессии под управлением Agent HUD. Взаимодействие с Antigravity Desktop/IDE требует Language Server. Старые версии `agy` могут [помешать текущей сессии](https://github.com/google-antigravity/antigravity-cli/issues/1884) и дополнительно израсходовать квоту. Agent HUD сохраняет свои сессии в отдельной папке. [Результаты тестов 1.5.22 и 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Локальный Language Server Antigravity.** Включает все опциональные функции, включая десктопное приложение. Поддержка Google указывала, что сторонним приложениям [не следует вызывать этот внутренний интерфейс](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602). Мы рекомендуем использовать `agy`.

При любом маршруте (или без него) возврат в 1 клик открывает Antigravity или папку сессии, а сохранённые учётные данные Antigravity никогда не читаются. Подробнее: [наш вопрос к Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) и [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Полная таблица возможностей и ограничений</summary>

| Агент | Токены и сессии | Квота | Живой статус | Подтверждения | Вопросы | Ответы | Возврат в 1 клик | Ходы и вызовы | Сообщения агентов |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Баланс | ✓ | ✓ | ✓ | ✓ | Окно | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | По выбору | По выбору | По выбору | Приложение | ✓ | По выбору |
| **Gemini&nbsp;Desktop** | Сессии | Вручную |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Ограничено |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Проект | Ограничено | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | Сессии | ✓ | ✓ |  |  | ✓ |  |  | Ограничено |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Ограничено |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Ограничено |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Ограничено |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**Ограничения доставки**

Клиенты с пометкой **Ограничено** обычно принимают сообщения в конце хода. Другие агенты не могут создавать в них сессии. Интерактивный Qoder CLI принимает сообщения и при простое. OpenCode 2, Qoder CN и QoderWork только принимают сообщения.

**Настройка клиентов**

| Клиент | Требования и ограничения |
| --- | --- |
| Codex | Для согласования действий проверьте путь к хуку и подтвердите доверие к нему в Codex CLI. |
| DeepSeek Harness | Установите плагин в **Настройки → Агенты → DeepSeek** для вопросов и разрешений. В macOS и Windows переход активирует существующее окно. |
| Gemini Desktop | В macOS кешированные сессии отображаются по локальному ID. Заголовки и сообщения зашифрованы. Папка задачи указывает на Task. Расход режима кода учитывается только в Antigravity. |
| Kimi Code | При запущенном Kimi Code или `kimi web` протокол [KAP](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html) по умолчанию позволяет получать сообщения в простое и создавать сессии. Иначе доставка ждёт конца хода. Agent HUD сам Kimi Code не запускает. |
| GitHub Copilot CLI | Включите одобрения и проверку квоты отдельно. |
| Cursor | Для подсчёта токенов нужна версия 3.27 или новее. Облачные чаты открываются напрямую, локальные — через папку проекта. |
| Grok Build | В macOS откройте Grok Build, чтобы начать или продолжить текстовый чат в Agent HUD. В боковой панели классического окна Agents Window новые чаты могут не отображаться. |
| Qoder, WorkBuddy, TRAE | Для квот войдите на сайт поставщика в Agent HUD. TRAE требует глобальных хуков и показывает только сессии. Для токенов и ходов Qoder нужен свой ключ или `QODER_EXPOSE_TOKEN_USAGE`. |
| Factory Droid, Devin | Для Factory Droid нужен ключ Factory API. Devin использует локальный кеш CLI. |
| Grok Bot | Серверы Cursor сообщают суточные токены и недельную квоту общего аккаунта. Для разных аккаунтов квота берётся из кеша бота. После объединения с SuperGrok видны только сессии, общая квота отображается у Cursor. |

В Gemini Desktop опция **Квота и уведомления о подтверждениях задач** изначально отключена. Включите её в **Настройки → Агенты → Gemini Desktop** и разрешите универсальный доступ. Откройте **Settings → Usage limits** в английском интерфейсе Gemini и обновите данные в HUD. Доступ к папке Task подтвердите в Gemini.

Для перехода к панели терминала нужен iTerm2. Qoder включает Qoder CN и QoderWork, TRAE включает TRAE CN, Devin охватывает CLI и настольный клиент. Доступны квоты GLM Coding Plan, OpenCode Go, MiniMax и Volcengine Ark.

</details>

## Сообщество

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Участие в проекте](CONTRIBUTING.md)

Укажите ОС, версии приложения и клиента и шаги для воспроизведения ошибки. Удалите из журналов и снимков экрана ключи, коды сопряжения и личную переписку.

### Группа WeChat · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Группа WeChat · QR" width="232"></p>

Код действует до 7 января 2027 года по пекинскому времени. Если срок истёк или группа заполнена, используйте Discord.

[Планы](https://agenthud.app/docs/en/help/coming-soon/) · [Частые вопросы](https://agenthud.app/docs/en/help/compare/) · [Документация для разработчиков](https://agenthud.app/docs/en/developers/architecture/) · [Теги версий](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### История звёзд

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
