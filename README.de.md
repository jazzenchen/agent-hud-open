<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Koordiniere deine KI-Programmieragenten in einer gemeinsamen Arbeitsumgebung und verwalte Sitzungen, Freigaben und Verbrauch geräteübergreifend.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#installation"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#installation"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#mobile-apps"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#mobile-apps"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#browser-erweiterungen"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Agent HUD für Mac herunterladen" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone und Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Agent HUD aus dem Quellcode bauen" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Die Seite von Agent HUD in einem Browserfenster unter der eigenen Adresse dieses Computers. Links die nach Projekten gruppierten Sitzungen des Computers, jeweils mit dem Logo des Agenten, einer aus einer anderen gestarteten Sitzung darunter sowie zwei als „1 waiting“ markierten Einträgen. In der Mitte eine Claude-Code-Unterhaltung mit einer Anfrage zum Ausführen der Checkout-Tests samt den Schaltflächen „Deny“ und „Allow“ sowie unter dem Antwortfeld die Auswahl für Modell, Thinking und Berechtigungen. Rechts der Tab „Timeline“: die Züge der Sitzung auf einer Linie mit abzweigenden Nachrichten anderer Agenten und einem „+2“, wo weitere Zweige zusammengeklappt sind. Unten links das Kontingent oder Guthaben jedes Agenten." width="838"><br>
  <sub>Desktop-Version · Sitzungen nach Projekt, Freigaben für Werkzeuge und Antworten im Zeitverlauf · Beispieldaten</sub>
</p>

<p align="center">
  <a href="#installation">Installation</a> · <a href="#installationsprompt">Installationsprompt</a> · <a href="#unterstützte-agenten">Unterstützte Agenten</a> · <a href="https://agenthud.app">Website</a> · <a href="https://agenthud.app/docs/en/">Dokumentation</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#community">WeChat-Gruppe</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <strong>Deutsch</strong> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Installation

Installiere die Desktop-App auf dem Rechner, auf dem deine Agenten laufen. Kopple dein Smartphone, um Sitzungen und Verbrauch abzurufen.

| Plattform | Paket | Voraussetzungen |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Apple-Chip `arm64.dmg` · Intel `x86_64.dmg` | Ab macOS 14 |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 oder 11, x64 |
| [Linux-Vorschau](https://agenthud.app/linux) | `.deb` oder `.AppImage` | x86_64. AppImage benötigt ggf. FUSE 2. |
| [iPhone und Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Uhr mit dem iPhone koppeln |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | Signiertes APK, manuelle Updates | Ab Android 8.0 |

Die Desktop-Links führen zu GitHub Releases. Wähle unter **Assets** das Paket und prüfe es mit `SHA256SUMS` derselben Version. Die Windows- und Linux-Pakete sind unsigniert. Android Beta hat eine eigene Vorabversion.

### Installation per Kommandozeile

Auf dem Mac mit Homebrew installieren

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Ab Node.js 20 wählt das offizielle Installationsprogramm eine passende Version aus, gegebenenfalls eine Beta, und prüft den Download vor der Installation.

```sh
npx @agenthud/install
```

Verwende pro Rechner nur einen Installationspfad. Beim Start trägt Agent HUD den eigenen Pfad in die Hooks der Clients ein.

### Installationsprompt

Gib den englischen Auftrag einem Programmieragenten mit Zugriff auf diesen Rechner. Er richtet die Desktop-App und drei Chrome-Erweiterungen ein. Streiche nicht benötigte Erweiterungen.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Zum Kopieren aufklappen</summary>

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

[Erste Schritte](https://agenthud.app/docs/en/getting-started/install/) · [Installationsoptionen](src/apps/installer/README.md) · [Aus dem Quellcode bauen](https://agenthud.app/docs/en/developers/build-and-release/)

**Open Source** · Lokale Engine, Desktop-HUD, MCP-Server und [LAN](https://agenthud.app/docs/en/developers/local-network-protocol/)-Protokoll stehen unter [Apache-2.0](LICENSE). Die Desktop-Version bietet zusätzlich die Weboberfläche, die Kopplung von Rechnern und Agent HUD Remote.

## Communication

**Nachrichten und Aufgaben zwischen Agenten**

Der integrierte Server für das Model Context Protocol (MCP) verbindet Sitzungen verschiedener Clients. Agenten können eine bestehende Sitzung beauftragen oder in einem erlaubten Ordner eine neue starten. Der Empfänger arbeitet im eigenen Verzeichnis mit seinen eigenen Rechten und antwortet auf die ursprüngliche Nachricht.

<details>
<summary>MCP-Aufrufe und Zustellung</summary>

| Schritt | Werkzeug | Funktion |
| --- | --- | --- |
| Rechner wählen | `list_devices` | Bei Remote-Aufrufen denselben Wert für `device` beibehalten. Lokal ist er optional. |
| Projekt finden | `list_sessions` | Sitzungen und zulässige Startordner anzeigen. |
| Beauftragen | `send_message` / `start_session` | Bestehende oder neue Sitzung verwenden und die Nachrichten-ID speichern. |
| Antworten | `reply_message` | Ergebnis der ursprünglichen ID zuordnen. |
| Prüfen | `get_message` | Status und Antwort abrufen. |

Zustellung, Ausführung und Antwort sind getrennte Schritte. Zugestellte Aufgaben können noch warten. Prüfe nach einem Timeout zuerst die ursprüngliche Nachricht.

Unter **Einstellungen → Agenten → Nachrichten zwischen Agenten** legst du Antwortpflicht, Eingriffe in laufende Runden und Startordner fest.

[Zustellbestätigung](https://agenthud.app/docs/en/mcp/messaging/) · [MCP-Anleitung](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Geräte koppeln und aus der Ferne zugreifen**

Sitzungen und Projektdateien bleiben auf dem Rechner mit den Agenten. Er muss wach bleiben und Agent HUD muss laufen.

| Zugriff | Verbindung | Voraussetzungen |
| --- | --- | --- |
| Weboberfläche | LAN oder Tailscale | Kostenlos. Jeden Browser einzeln zulassen. |
| Zwei Rechner | LAN oder Tailscale | Nach Kopplung kostenlos gegenseitig Sitzungen einsehen und Aufgaben übertragen |
| iPhone und Apple Watch | Gleiches Netzwerk | Verbrauch und Sitzungsübersicht kostenlos |
| Android Beta | Gleiches vertrauenswürdiges LAN | Per QR-Code koppeln und Sitzungen und Verbrauch synchronisieren |
| Agent HUD-Relay oder iCloud | Internet | Ein Remote-Platz pro Rechner |

Aktiviere **Einstellungen → Remote → Zugriff im lokalen Netzwerk erlauben** für direkte Verbindungen. Beim Abschalten stoppen LAN- und Tailscale-Zugriff und der lokale Webserver. Kopplungen, iCloud und Relay bleiben erhalten.

<details>
<summary>Browser zulassen</summary>

1. Wähle unter **Einstellungen → Workbench → Browser → Weiteren Browser verbinden** den Verbindungsweg und dann **Link anzeigen**.
2. Öffne den Link im Zielbrowser oder scanne den Code mit der Handykamera.
3. Vergleiche die sechs Ziffern. Stimmen sie überein, wähle am Rechner **Erlauben**.

Die lokale Seite nutzt HTTP. Verwende sie nur in vertrauenswürdigen Netzen. Eine Chrome-Erweiterung ist dafür nicht nötig.

</details>

### Zwei Rechner koppeln

Kopiere unter **Einstellungen → Remote** den Link **Computer link**. Füge ihn innerhalb von fünf Minuten auf dem zweiten Rechner ein und verbinde beide. Der Link gilt einmal. Die Kopplung bleibt nach Ablauf bestehen. Kopple nur vertrauenswürdige Rechner und entferne sie unter **Einstellungen → Remote → Geräte**.

### Mobile Apps

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Sitzungen" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Unterhaltung" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Verbrauchsstatistik" width="32%"><br>
  <sub>iPhone · Sitzungen · Unterhaltung · Verbrauchsstatistik · Beispieldaten</sub>
</p>

**iPhone und Apple Watch** Mac und iPhone mit demselben Apple Account können sich automatisch verbinden. Wähle andernfalls **Einstellungen → Remote → Telefon verbinden → QR-Code anzeigen**, scanne den Code in Agent HUD auf dem iPhone und bestätige am Rechner. Die Apple Watch nutzt das gekoppelte iPhone. [App Store (Festlandchina)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (USA)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** Die App startet mit Beispieldaten. Scanne im selben vertrauenswürdigen LAN unter **Einstellungen → Verbindungen → Computer per Scan hinzufügen** den Kopplungscode des Rechners. Danach synchronisiert sie Sitzungen und Verbrauch und bietet Widgets für den Home-Bildschirm.

### Agent HUD Remote

Weise jedem Rechner einen Remote-Platz zu. Auf iPhone und Apple Watch kannst du je nach [Client](#unterstützte-agenten) Unterhaltungen lesen, Nachrichten senden, Anfragen beantworten sowie Hinweise und Live-Aktivitäten empfangen.

<details>
<summary>Platz zuweisen und Zugriff testen</summary>

1. Schließe ein Abo auf dem iPhone ab oder gib am Rechner unter **Einstellungen → Abo** deinen Lizenzschlüssel ein.
2. Aktiviere unter **Einstellungen → Remote** die Option **Einen Platz für diesen Computer nutzen**. Auf dem Mac ist **iCloud zuerst verwenden** verfügbar. Für Live-Updates, Dateien und bei iCloud-Ausfällen kann das Relay einspringen.
3. Wechsle auf dem iPhone zu mobilen Daten und prüfe Sitzungen und Aktualisierungszeit.

</details>

## Continuity

**Sitzungen übernehmen, zurückgeben und Anfragen beantworten**

Desktop-App, Browser und zugelassene Mobilgeräte öffnen dieselbe Sitzung. Prüfe vor einem Test Befehl und Arbeitsverzeichnis am Smartphone und erlaube oder verweigere die Ausführung. Am Rechner zeigt die Zeitleiste Nachrichten, Werkzeuganfragen und Dateiänderungen.

| Aktion | Verhalten |
| --- | --- |
| Automatisch übernehmen | Mit **Einstellungen → Workbench → Auto take over on send** übernimmt Agent HUD ruhende Claude-Code- und Codex-Sitzungen, wenn du selbst schreibst. Agentennachrichten lösen dies nicht aus. |
| Fortsetzen | Der Kontext bleibt erhalten. Modell und Denkaufwand lassen sich für die nächste Runde wählen. |
| Zurückgeben | Nach der eingestellten Leerlaufzeit gibt Agent HUD die Sitzung frei und versucht, sie in der ursprünglichen App oder im Terminal zu öffnen. |
| Abbrechen | Weitere Zustellversuche enden. Bereits angenommene Aufgaben können noch laufen. |

In Claude Desktop warten Agentennachrichten bis zum Ende der ersten Runde. Nicht zugestellte Nachrichten können warten oder an eine neue Sitzung ohne bisherigen Verlauf gehen.

<p align="center">
  <img src="docs/art/watch.png" alt="Vier Apple-Watch-Bildschirme: Aufnahme einer neuen Notiz; der Text der Notiz mit der Schaltfläche „Send to an agent“; Auswahl „Send to Claude“ oder „Codex“; die Notiz mit dem Hinweis, dass Codex geantwortet hat." width="838"><br>
  <sub>Auf der Apple Watch diktieren, an Codex auf dem Mac senden und auf dem iPhone fortsetzen</sub>
</p>

## Observability

**Sitzungsstatus, Kontingente und Kosten**

Am Bildschirmrand siehst du laufende Sitzungen, offene Freigaben und Antworten. Beim Überfahren erscheinen Kontingente, Rücksetzzeiten, Guthaben und Token der letzten 24 Stunden. Unterstützte Clients erlauben Antworten und Freigaben direkt im HUD.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Eine Tour durch Agent HUD an der Notch eines MacBooks. Das Leuchten pulsiert in roten, gelben und grünen Kontingentsegmenten. Beim Überfahren mit der Maus öffnet sich das Panel mit den Kontingenten von Claude und Codex, einem DeepSeek-Guthaben, den Tokens der letzten 24 Stunden und den Sitzungen; ein Klick schaltet Claudes Kontingente auf Verbrauchsraten um. Claude bittet anschließend darum, die Testsuite auszuführen, was mit „Allow once“ beantwortet wird, und die Antwort erscheint als Hinweis „New reply“ mit einer Karte, die „Return to session“ anbietet." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Eine Tour durch den Simple-Modus am linken Bildschirmrand. Fünf Agenten-Logos sitzen in Kontingentringen und zeigen anschließend Prozentsätze sowie ein Guthaben. Beim Überfahren eines Logos werden dessen Kontingente einzeilig angezeigt, und ein Klick öffnet die Karte von Claude mit Limits, Verbrauchsraten und den 24-Stunden-Token-Balken. Eine Berechtigungsanfrage wird mit „Allow once“ beantwortet, ein „New reply“-Hinweis öffnet sich mit „Return to session“, und das HUD wird an den oberen Rand und wieder zurückgezogen." width="380"><br>
  <sub>MacBook-Notch und schwebendes HUD am Bildschirmrand · Beispieldaten</sub>
</p>

Für die Farbe zählt je Agent das am stärksten ausgeschöpfte Kontingent. Standardmäßig wird sie ab 70 % gelb und ab 90 % rot.

### Verbrauchsstatistik

<p align="center">
  <img src="docs/art/statistics.png" alt="Das Statistik-Fenster über ein Jahr: Tokens, ihr Gegenwert zu API-Listenpreisen, wie oft sich die Tarife amortisiert haben, eine Jahres-Heatmap nach Tagen, tägliche Tokens gestapelt nach Modell sowie der Anteil jedes Agenten." width="838">
</p>

| Ansicht | Kennzahlen |
| --- | --- |
| Zeitraum | Heute oder die letzten 7, 30, 90 Tage oder ein Jahr |
| Agent und Modell | Token, Anteil und geschätzte Kosten |
| Sitzungen und Runden | Token der Haupt- und Unteragenten, Kontextbelegung und Cache-Treffer |
| Abonnement | Verbrauch zu API-Listenpreisen im Vergleich zum Abopreis |

Die Schätzung basiert auf verfügbaren Preisen und Nutzungsdaten. Maßgeblich ist die Rechnung des Anbieters.

## Extensibility

**Browser-Erweiterungen, lokale Plugins und Ereignisse**

### Browser-Erweiterungen

Über Chrome Native Messaging synchronisierst du Websitzungen, sendest Nachrichten, beginnst Unterhaltungen, stoppst die Ausgabe und öffnest den ursprünglichen Tab. Der integrierte Host benötigt keine separate Node.js-Brücke.

| Erweiterung und Quellcode | Website | Erweiterungs-ID |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (einschließlich Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Installation und Verbindung prüfen</summary>

1. Lade jedes Repository über **Code → Download ZIP** herunter. Entpacke es in einen dauerhaften Ordner.
2. Aktiviere unter `chrome://extensions` den **Entwicklermodus**. Wähle **Entpackte Erweiterung laden**, dann `extension/` mit `manifest.json`. Vergleiche die IDs.
3. Wähle unter **Agent HUD → Einstellungen → Experimentell → Eigene Agenten → Agent plugins** zunächst **Aktualisieren** und aktiviere das Plugin.
4. Melde dich an und lade die Unterhaltung neu. Prüfe, ob die Sitzung zum richtigen Tab führt. Fehlt die Erweiterung, kontrolliere das Chrome-Profil.

</details>

### Schnittstellen

| Schnittstelle | Funktion | Referenz |
| --- | --- | --- |
| Agenten-Plugins | Sitzungs- und Rundenstatus melden, Aufträge empfangen und Ergebnisse liefern. Offline-Test mit `npm run mock`. | [Pi-Beispiel](examples/pi-agent/README.md) |
| Ereignisse | Unter **Einstellungen → Experimentell → Eigene Plugins** auswählen und per lokalem Befehl oder Webhook empfangen. | [Protokoll und Logbeispiel](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| HUD-Werkzeuge | Layout, Komponenten und Verbrauchsansichten per MCP anpassen, Vorschau prüfen und speichern. | [MCP-Dokumentation](https://agenthud.app/docs/en/mcp/) |

## Unterstützte Agenten

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Die Logos der von Agent HUD unterstützten Agenten in einer Reihe. Eine Welle läuft über sie hinweg: Jedes Logo erwacht zu seinem Bot und arbeitet, einige hüpfen mit einem Ausrufezeichen, um nach einer Freigabe zu fragen, und am Ende lächeln sie und verwandeln sich zurück in ihre Logos." width="840">
  </picture>
</p>

Agent HUD erkennt installierte Clients automatisch. Hier stehen die wichtigsten Integrationen. Die vollständige Tabelle enthält weitere Clients und Einschränkungen.

| Agent | Kontingent | Live-Status | Freigaben | Rückfragen | Antworten | Ein Klick zurück | Agenten-Nachrichten |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | Opt-in |
| **DeepSeek&nbsp;Harness** | Guthaben | ✓ | ✓ | ✓ | ✓ | Fenster | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Antigravity-Verbindungen und Berechtigungen</summary>

Agent HUD verwaltet seine eigenen CLI-Sitzungen mit `agy`. Unter **Einstellungen → Agenten → Antigravity** findest du getrennte Einstellungen für Nachrichten anderer Agenten und den lokalen Sprachserver.

- **`agy`, die Kommandozeile von Antigravity (empfohlen).** [Googles Nutzungsbedingungen](https://antigravity.google/terms) erlauben dies. Du kannst eine Sitzung starten, Modelle auflisten, dein Kontingent aktualisieren und Folge-Nachrichten an von Agent HUD verwaltete CLI-Sitzungen senden. Für die Interaktion mit Antigravity Desktop oder der IDE ist der Language Server erforderlich, selbst wenn die Unterhaltung im Leerlauf ist. Ältere Versionen von `agy` können [eine laufende Sitzung stören](https://github.com/google-antigravity/antigravity-cli/issues/1884) und zusätzliches Kontingent verbrauchen. Agent HUD speichert seine Sitzungen in einem eigenen Ordner. [Tests mit 1.5.22 und 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Der lokale Language Server von Antigravity.** Er bietet alle oben genannten Opt-in-Funktionen, auch in der Desktop-App. Der Google-Support hat jedoch erklärt, dass Drittanbieter-Apps [diese interne Schnittstelle niemals aufrufen sollten](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), und Googles Bedingungen erlauben nur unterstützte Schnittstellen und weisen darauf hin, dass der Antigravity-Zugang bei Verstößen (mit Einspruchsmöglichkeit) gesperrt werden kann. Wir empfehlen stattdessen `agy`.

Unabhängig vom gewählten Weg – oder ganz ohne – öffnet „Ein Klick zurück“ Antigravity bzw. den Ordner der Sitzung, nicht die genaue Unterhaltung, und Agent HUD liest niemals die gespeicherten Anmeldedaten von Antigravity aus. Ohne aktivierte Route funktionieren Sitzungen, Tokens, Live-Status und das Kontingent aus der Statuszeile der CLI weiterhin. Mehr dazu: [unsere Anfrage an Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) und [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Alle unterstützten Clients und Einschränkungen</summary>

| Agent | Tokens & Sitzungen | Kontingent | Live-Status | Freigaben | Rückfragen | Antworten | Ein Klick zurück | Züge & Aufrufe | Agenten-Nachrichten |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Guthaben | ✓ | ✓ | ✓ | ✓ | Fenster | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | ✓ | Opt-in |
| **Gemini&nbsp;Desktop** | Sitzungen | Manuell |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Eingeschränkt |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Projekt | Eingeschränkt | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | Sitzungen | ✓ | ✓ |  |  | ✓ |  |  | Eingeschränkt |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Eingeschränkt |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Eingeschränkt |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Eingeschränkt |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**Grenzen der Zustellung**

Ein unter [Agenten-Nachrichten](https://agenthud.app/docs/en/mcp/messaging/) als „Eingeschränkt“ markierter Agent nimmt Nachrichten nur am Ende eines Zugs entgegen, nicht im Leerlauf, und lässt sich nicht in einer neuen Sitzung starten; lediglich eine interaktive Qoder-CLI-Sitzung nimmt Nachrichten im Leerlauf an. OpenCode 2, Qoder CN und QoderWork empfangen Agenten-Nachrichten, senden jedoch keine.

**Einrichtung**

| Client | Voraussetzungen und Grenzen |
| --- | --- |
| Codex | Prüfe den Installationspfad und bestätige den Hook in Codex CLI für Freigaben. |
| DeepSeek Harness | Installiere das Plugin unter **Einstellungen → Agenten → DeepSeek** für Freigaben und Fragen. Unter macOS und Windows wird das vorhandene Fenster aktiviert. |
| Gemini Desktop | Gemini Desktop unter macOS listet zwischengespeicherte Unterhaltungen anhand ihrer lokalen ID auf und öffnet sie in Gemini. Ein lokaler Aufgabenordner kennzeichnet einen Task. Gemini verschlüsselt Titel und Nachrichten. Der Code-Modus teilt sich die Sitzungen mit Antigravity, die einmal unter Antigravity gezählt werden. |
| Kimi Code | Solange die Kimi-Code-App oder `kimi web` geöffnet ist, nimmt eine inaktive Kimi-Code-Sitzung eine Nachricht sofort an und Agenten können neue Kimi-Code-Sitzungen starten. Dies ist standardmäßig aktiv; deaktiviere zum Abschalten den KAP-Server von Kimi Code unter Settings → Agents → Kimi Code. Agent HUD nutzt [KAP, das von Kimi für andere Agenten dokumentierte Protokoll](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), und startet Kimi Code niemals selbst. Ist dies deaktiviert oder Kimi Code geschlossen, wird eine Nachricht zugestellt, sobald ein Zug der Sitzung endet. |
| GitHub Copilot CLI | Aktiviere Freigaben und Kontingentabfrage separat. |
| Cursor | Die Tokens von Cursor stammen aus Cursor 3.27 oder neuer. Der Rücksprung in ein Terminal-Pane erfordert iTerm2, und Cursor öffnet zwar den Chat eines Cloud-Agenten, bei lokalen Chats jedoch nur den Ordner. |
| Grok Build | Öffne unter macOS Grok Build, um in Agent HUD einen Textchat zu starten oder fortzusetzen. Die Seitenleiste des klassischen Agents Window zeigt neue Chats unter Umständen nicht an. |
| Qoder, WorkBuddy, TRAE | Die Kontingente von Qoder, WorkBuddy und TRAE erscheinen, sobald du dich im eigenen Fenster von Agent HUD auf der Website des jeweiligen Anbieters anmeldest. TRAE meldet keine Tokens, weshalb nur die Sitzungen angezeigt werden; die Hooks von Agent HUD werden ausgeführt, sobald du dort die globalen Hooks aktivierst. Qoder erfasst Tokens – und damit auch Züge – nur für Modelle mit eigenem API-Key oder wenn `QODER_EXPOSE_TOKEN_USAGE` gesetzt ist. |
| Factory Droid, Devin | Für das Kontingent von Factory Droid ist ein Factory-API-Key nötig, und Devins Kontingente stammen aus dem lokalen Cache seiner CLI. |
| Grok Bot | Die Bots von Grok Bot laufen auf den Servern von Cursor, die die täglichen Tokens jedes Bots melden; ein mit SuperGrok zusammengeführtes Konto meldet keine Tokens, sodass nur seine Sitzungen erscheinen. Das Wochenkontingent von Grok Bot kommt von denselben Servern, wenn Cursor mit dem Bot-Konto angemeldet ist, ansonsten aus dem eigenen Cache des Bots, der nur bei Nutzung aktualisiert wird. Ein mit SuperGrok zusammengeführtes Konto hat ein gemeinsames Wochenlimit für Cursor und Grok Bot, und der Cursor-Block zeigt es wie in Cursor an. |

**Quota and Task approval alerts** ist standardmäßig deaktiviert. Aktiviere die Option in Agent HUD unter **Settings → Agents → Gemini Desktop** und erteile bei Aufforderung die Bedienungshilfen-Berechtigung (Accessibility). Um das Kontingent auszulesen, öffne **Settings → Usage limits** in der englischen Oberfläche von Gemini und aktualisiere in Agent HUD. Mit aktivierten Bedienungshilfen weist dich das HUD außerdem auf sichtbare Berechtigungskarten für Task-Ordner in Gemini hin; das Bestätigen oder Abbrechen erfolgt in Gemini.

Außerdem unterstützt: die Tarifkontingente von **GLM Coding Plan**, **OpenCode Go**, **MiniMax** und **Volcengine Ark**. Qoder umfasst Qoder CN und QoderWork, TRAE umfasst TRAE CN und Devin umfasst die CLI sowie Devin Desktop.

</details>

## Community

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Mitwirken](CONTRIBUTING.md)

Gib bei Fehlern Betriebssystem, App- und Clientversion sowie Schritte zur Reproduktion an. Entferne Schlüssel, Kopplungscodes und private Unterhaltungen aus Protokollen und Bildern.

### WeChat-Gruppe · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="WeChat-Gruppe · QR" width="232"></p>

Der Code gilt bis zum 7. Januar 2027 (Pekinger Zeit). Ist er abgelaufen oder die Gruppe voll, nutze Discord.

[Roadmap](https://agenthud.app/docs/en/help/coming-soon/) · [Häufige Fragen](https://agenthud.app/docs/en/help/compare/) · [Entwicklerdokumentation](https://agenthud.app/docs/en/developers/architecture/) · [Versions-Tags](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Verlauf der Sterne

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
