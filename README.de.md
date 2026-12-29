<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>Eine Werkbank für deine KI-Agenten.</strong><br>
  Auf deinem Bildschirm. Auf deinem iPhone. An deinem Handgelenk.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Agent HUD für Mac herunterladen" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone und Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Agent HUD aus dem Quellcode bauen" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Website</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#community">WeChat-Gruppe</a> · <a href="#unterstützte-agenten">Unterstützte Agenten</a> · <a href="docs/README.md">Dokumentation</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <strong>Deutsch</strong> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Die Seite von Agent HUD in einem Browserfenster unter der eigenen Adresse dieses Computers. Links die nach Projekten gruppierten Sitzungen des Computers, jeweils mit dem Logo des Agenten, einer aus einer anderen gestarteten Sitzung darunter sowie zwei als „1 waiting“ markierten Einträgen. In der Mitte eine Claude-Code-Unterhaltung mit einer Anfrage zum Ausführen der Checkout-Tests samt den Schaltflächen „Deny“ und „Allow“ sowie unter dem Antwortfeld die Auswahl für Modell, Thinking und Berechtigungen. Rechts der Tab „Timeline“: die Züge der Sitzung auf einer Linie mit abzweigenden Nachrichten anderer Agenten und einem „+2“, wo weitere Zweige zusammengeklappt sind. Unten links das Kontingent oder Guthaben jedes Agenten." width="838"><br>
  <sub>Alle Sitzungen deiner Agenten auf einer Seite, bereitgestellt von deinem eigenen Computer · Beispieldaten</sub>
</p>

Deine Agenten arbeiten auf deinem Computer. Agent HUD bringt sie an einem Ort zusammen: Sieh auf einen Blick, wer gerade arbeitet und wer auf dich wartet, nimm eine Unterhaltung wieder auf und triff die nächste Entscheidung – am Schreibtisch und auch unterwegs.

## Installation

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, mit Homebrew
npx @agenthud/install                            # Mac, Windows oder Linux, mit Node.js
```

Oder lade das [Release](https://agenthud.app/mac) herunter. Wenn dir Agent HUD hilft, unterstützt ein Stern auf GitHub andere dabei, es zu entdecken.

## Eine Werkbank, in jedem Browser.

**Alle Sitzungen an einem Ort.** Das [Release](https://agenthud.app/mac) stellt die oben gezeigte Oberfläche direkt von deinem Computer bereit. Öffne sie auf diesem Computer oder auf einem Smartphone, Tablet oder einem anderen Rechner im selben Netzwerk.

- **Sehen, wer wartet**: Jede Sitzung, gruppiert nach Projekt und mit dem Symbol ihres Agenten.
- **Direkt dort freigeben**: Tool-Aufrufe erlauben oder ablehnen, Fragen beantworten, antworten oder eine neue Sitzung starten.
- **Die Arbeit verfolgen**: Den Plan im Verlauf verfolgen und sehen, was der Agent in jeder Datei geändert hat.

## Auf deinem Bildschirm.

**Deine Agenten auf einen Blick.** Der Bildschirmrand zeigt dir, wer noch beschäftigt ist, wer fertig ist und wer auf dich wartet.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Eine Tour durch Agent HUD an der Notch eines MacBooks. Das Leuchten pulsiert in roten, gelben und grünen Kontingentsegmenten. Beim Überfahren mit der Maus öffnet sich das Panel mit den Kontingenten von Claude und Codex, einem DeepSeek-Guthaben, den Tokens der letzten 24 Stunden und den Sitzungen; ein Klick schaltet Claudes Kontingente auf Verbrauchsraten um. Claude bittet anschließend darum, die Testsuite auszuführen, was mit „Allow once“ beantwortet wird, und die Antwort erscheint als Hinweis „New reply“ mit einer Karte, die „Return to session“ anbietet." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Eine Tour durch den Simple-Modus am linken Bildschirmrand. Fünf Agenten-Logos sitzen in Kontingentringen und zeigen anschließend Prozentsätze sowie ein Guthaben. Beim Überfahren eines Logos werden dessen Kontingente einzeilig angezeigt, und ein Klick öffnet die Karte von Claude mit Limits, Verbrauchsraten und den 24-Stunden-Token-Balken. Eine Berechtigungsanfrage wird mit „Allow once“ beantwortet, ein „New reply“-Hinweis öffnet sich mit „Return to session“, und das HUD wird an den oberen Rand und wieder zurückgezogen." width="380"><br>
  <sub>Notch-Modus an der MacBook-Notch · Simple-Modus an jedem Bildschirmrand · Beispieldaten</sub>
</p>

- **Leuchten**: Eine Farbe pro Agent, bestimmt durch sein am stärksten genutztes Kontingent. Grün, ab 70 % Nutzung gelb, ab 90 % rot.
- **Hover**: Kontingente samt Reset-Zeiten, Guthaben, die Tokens der letzten 24 Stunden und alle Sitzungen.
- **Anfragen**: Direkt im HUD erlauben, ablehnen oder beantworten und mit einem Klick zur Sitzung zurückspringen.

## Auf deinem iPhone.

**Bleib in Bewegung, wenn Entscheidungen anstehen.** Verfolge auf dem iPhone den Fortschritt, lies Antworten und führe die Unterhaltung fort. Wenn ein Agent an einen Punkt kommt, an dem nur du entscheiden kannst, antwortest du direkt dort.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD auf dem iPhone. Startseite: das Wochenlimit von Claude und eine Anfrage, die auf Freigabe wartet. Sitzungen: die heutigen Tokens und die Sitzungen nach Projekt, wobei eine aus einer anderen gestartete Sitzung darunter aufgeführt ist. Eine Sitzungsseite mit den Tabs „Conversation“, „Timeline“, „Tasks“ und „Changes“ sowie der Anfrage in der Unterhaltung." width="838">
</p>

## An deinem Handgelenk.

**Am Handgelenk starten, auf dem iPhone weitermachen.** Heb das Handgelenk, sprich eine Idee ein – und daraus wird eine Sitzung auf deinem Mac zu Hause. Die Antwort kommt zurück auf deine Watch.

<p align="center">
  <img src="docs/art/watch.png" alt="Vier Apple-Watch-Bildschirme: Aufnahme einer neuen Notiz; der Text der Notiz mit der Schaltfläche „Send to an agent“; Auswahl „Send to Claude“ oder „Codex“; die Notiz mit dem Hinweis, dass Codex geantwortet hat." width="838"><br>
  <sub>Eine auf der Apple Watch eingesprochene Notiz wird zu einer Codex-Sitzung auf dem Mac · Für iPhone und Watch außerhalb des Heimnetzwerks wird <a href="#agent-hud-remote">Agent HUD Remote</a> benötigt</sub>
</p>

## Lass deine Agenten miteinander sprechen.

**Eine Unterhaltung fortsetzen.** Wenn Agent HUD eine kompatible Claude-Code- oder Codex-Sitzung verwaltet, kannst du Modell und Reasoning-Aufwand für den nächsten Schritt wählen. **Hand back** versucht, den ursprünglichen Client wieder zu öffnen. Wartet Claude Desktop noch auf deine erste Nachricht, folgen eingereihte Agenten-Nachrichten nach diesem ersten Zug.

**Nachrichten, die auf dich warten.** Reihe eine Nachricht für die ursprüngliche Sitzung ein, sieh dir die Unterhaltung an oder sende sie ohne Verlauf an eine neue Sitzung. **Cancel sending** stoppt weitere Zustellversuche durch Agent HUD. Eine bereits vom Client angenommene Nachricht kann dennoch ausgeführt werden.

**Auch deine Agenten nutzen Agent HUD.** Über den integrierten MCP-Server kann Claude Code eine Codex-Sitzung bitten, eine Änderung zu prüfen und die Antwort zurückzuerhalten, oder eine neue Sitzung starten und die Aufgabe übergeben.

- **Eine Nachricht, nicht die ganze Unterhaltung**: Nur das, was der Agent schreibt, wird weitergegeben. Das Projekt selbst ist der gemeinsame Kontext.
- **Bau dir deine eigene Oberfläche**: Sag einem Agenten, wie das HUD aussehen soll, prüf die Vorschau und übernimm sie mit **Save**.

[Wie Agenten sich gegenseitig Nachrichten senden](https://agenthud.app/docs/en/mcp/messaging/)

## Unterstützte Agenten

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Die Logos der von Agent HUD unterstützten Agenten in einer Reihe. Eine Welle läuft über sie hinweg: Jedes Logo erwacht zu seinem Bot und arbeitet, einige hüpfen mit einem Ausrufezeichen, um nach einer Freigabe zu fragen, und am Ende lächeln sie und verwandeln sich zurück in ihre Logos." width="840">
  </picture>
</p>

Installiere die Agenten, die du verfolgen möchtest, und melde dich darin an; Agent HUD findet sie automatisch. Diese vier unterstützen den vollen Funktionsumfang:

| Agent | Kontingent | Live-Status | Freigaben | Rückfragen | Antworten | Ein Klick zurück | Agenten-Nachrichten |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | Opt-in |
| **DeepSeek&nbsp;Harness** | Guthaben | ✓ | ✓ | ✓ | ✓ | Fenster | ✓ |

**Bekanntes Problem: Antigravity.** Die oben als Opt-in markierten Funktionen sind standardmäßig deaktiviert. Agent HUD kann auf zwei Arten mit Antigravity zusammenarbeiten. Du aktivierst eine davon manuell unter Settings → Agents → Antigravity → Route, nachdem du die jeweiligen Risiken gelesen hast – die Wahl liegt bei dir.

- **`agy`, die Kommandozeile von Antigravity (empfohlen).** [Googles Nutzungsbedingungen](https://antigravity.google/terms) erlauben dies. Du kannst eine Sitzung starten, Modelle auflisten, dein Kontingent aktualisieren und Folge-Nachrichten an von Agent HUD verwaltete CLI-Sitzungen senden. Für die Interaktion mit Antigravity Desktop oder der IDE ist der Language Server erforderlich, selbst wenn die Unterhaltung im Leerlauf ist. `agy` hat einen bekannten Fehler: Seit Version 1.5.17 kann ein neu gestartetes `agy` eine Unterhaltung übernehmen, die gerade von einem anderen `agy` ausgeführt wird ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), was deine Arbeit stören und – manchmal erheblich – Kontingent verbrauchen kann. Wir haben das Problem in 1.5.18 und 1.5.21 reproduziert und keine Möglichkeit gefunden, es von außen zu verhindern. Daher empfehlen wir, diesen Weg nur zu nutzen, wenn keine andere Antigravity-CLI-Sitzung aktiv ist.
- **Der lokale Language Server von Antigravity.** Er bietet alle oben genannten Opt-in-Funktionen, auch in der Desktop-App. Der Google-Support hat jedoch erklärt, dass Drittanbieter-Apps [diese interne Schnittstelle niemals aufrufen sollten](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), und Googles Bedingungen erlauben nur unterstützte Schnittstellen und weisen darauf hin, dass der Antigravity-Zugang bei Verstößen (mit Einspruchsmöglichkeit) gesperrt werden kann. Wir empfehlen stattdessen `agy`.

Unabhängig vom gewählten Weg – oder ganz ohne – öffnet „Ein Klick zurück“ Antigravity bzw. den Ordner der Sitzung, nicht die genaue Unterhaltung, und Agent HUD liest niemals die gespeicherten Anmeldedaten von Antigravity aus. Ohne aktivierte Route funktionieren Sitzungen, Tokens, Live-Status und das Kontingent aus der Statuszeile der CLI weiterhin; unter Windows, wo sich die Statuszeile nicht installieren lässt, benötigt das Kontingent eine der beiden Routen. Mehr dazu: [unsere Anfrage an Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) und [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>Die anderen 25 Agenten und was jeweils funktioniert</strong></summary>

| Agent | Tokens & Sitzungen | Kontingent | Live-Status | Freigaben | Rückfragen | Antworten | Ein Klick zurück | Züge & Aufrufe | Agenten-Nachrichten |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Guthaben | ✓ | ✓ | ✓ | ✓ | Fenster | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opt-in | Opt-in | Opt-in | App | ✓ | Opt-in |
| **Gemini&nbsp;Desktop** | Sitzungen | Manuell |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Eingeschränkt |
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

Gemini Desktop unter macOS listet zwischengespeicherte Unterhaltungen anhand ihrer lokalen ID auf und öffnet sie in Gemini. Ein lokaler Aufgabenordner kennzeichnet einen Task. Gemini verschlüsselt Titel und Nachrichten. **Quota and Task approval alerts** ist standardmäßig deaktiviert. Aktiviere die Option in Agent HUD unter **Settings → Agents → Gemini Desktop** und erteile bei Aufforderung die Bedienungshilfen-Berechtigung (Accessibility). Um das Kontingent auszulesen, öffne **Settings → Usage limits** in der englischen Oberfläche von Gemini und aktualisiere in Agent HUD. Der Code-Modus teilt sich die Sitzungen mit Antigravity, die einmal unter Antigravity gezählt werden. Mit aktivierten Bedienungshilfen weist dich das HUD außerdem auf sichtbare Berechtigungskarten für Task-Ordner in Gemini hin; das Bestätigen oder Abbrechen erfolgt in Gemini.

**Eingeschränkt** bei Nachrichten bedeutet, dass eine Nachricht erst zugestellt wird, wenn ein Zug der Sitzung endet: Eine inaktive Sitzung erhält sie erst, wenn du dort einen weiteren Zug startest.

**Kimi**: Solange die Kimi-Code-App oder `kimi web` geöffnet ist, nimmt eine inaktive Kimi-Code-Sitzung eine Nachricht sofort an und Agenten können neue Kimi-Code-Sitzungen starten. Dies ist standardmäßig aktiv; deaktiviere zum Abschalten den KAP-Server von Kimi Code unter Settings → Agents → Kimi Code. Agent HUD nutzt [KAP, das von Kimi für andere Agenten dokumentierte Protokoll](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), und startet Kimi Code niemals selbst. Ist dies deaktiviert oder Kimi Code geschlossen, wird eine Nachricht zugestellt, sobald ein Zug der Sitzung endet.

Außerdem unterstützt: die Tarifkontingente von **GLM Coding Plan**, **OpenCode Go**, **MiniMax** und **Volcengine Ark**. Qoder umfasst Qoder CN und QoderWork, TRAE umfasst TRAE CN und Devin umfasst die CLI sowie Devin Desktop. Für Freigaben der Codex CLI muss ihr Hook in Codex als vertrauenswürdig eingestuft sein (für die Codex-App ist nichts weiter nötig); Freigaben und Rückfragen von DeepSeek Harness erfordern das Plugin von Agent HUD (Settings → Agents → DeepSeek), und Freigaben sowie Kontingent für Copilot werden jeweils in den Settings aktiviert. Die Kontingente von Qoder, WorkBuddy und TRAE erscheinen, sobald du dich im eigenen Fenster von Agent HUD auf der Website des jeweiligen Anbieters anmeldest. TRAE meldet keine Tokens, weshalb nur die Sitzungen angezeigt werden; die Hooks von Agent HUD werden ausgeführt, sobald du dort die globalen Hooks aktivierst. Qoder erfasst Tokens – und damit auch Züge – nur für Modelle mit eigenem API-Key oder wenn `QODER_EXPOSE_TOKEN_USAGE` gesetzt ist. Der Rücksprung in ein Terminal-Pane erfordert iTerm2, und Cursor öffnet zwar den Chat eines Cloud-Agenten, bei lokalen Chats jedoch nur den Ordner. „Ein Klick zurück“ holt bei DeepSeek Harness unter macOS und Windows das Fenster der Desktop-App in den Vordergrund, nicht die Sitzung selbst; unter Windows enthält der Link bereits die Sitzung für den Fall, dass Harness dies künftig unterstützt. Ein unter [Agenten-Nachrichten](https://agenthud.app/docs/en/mcp/messaging/) als „Eingeschränkt“ markierter Agent nimmt Nachrichten nur am Ende eines Zugs entgegen, nicht im Leerlauf, und lässt sich nicht in einer neuen Sitzung starten; lediglich eine interaktive Qoder-CLI-Sitzung nimmt Nachrichten im Leerlauf an. OpenCode 2, Qoder CN und QoderWork empfangen Agenten-Nachrichten, senden jedoch keine. Für das Kontingent von Factory Droid ist ein Factory-API-Key nötig, und Devins Kontingente stammen aus dem lokalen Cache seiner CLI. Die Tokens von Cursor stammen aus Cursor 3.27 oder neuer. Die Bots von Grok Bot laufen auf den Servern von Cursor, die die täglichen Tokens jedes Bots melden; ein mit SuperGrok zusammengeführtes Konto meldet keine Tokens, sodass nur seine Sitzungen erscheinen. Das Wochenkontingent von Grok Bot kommt von denselben Servern, wenn Cursor mit dem Bot-Konto angemeldet ist, ansonsten aus dem eigenen Cache des Bots, der nur bei Nutzung aktualisiert wird. Ein mit SuperGrok zusammengeführtes Konto hat ein gemeinsames Wochenlimit für Cursor und Grok Bot, und der Cursor-Block zeigt es wie in Cursor an.

</details>

## Behalte deinen Token-Verbrauch im Blick.

**Kontingente zeigen dir, wie viel noch übrig ist. Die Token-Statistik zeigt dir, wofür es verbraucht wurde**: welche Agenten, Modelle und Sitzungen – und wie sich das im Zeitverlauf verändert hat.

<p align="center">
  <img src="docs/art/statistics.png" alt="Das Statistik-Fenster über ein Jahr: Tokens, ihr Gegenwert zu API-Listenpreisen, wie oft sich die Tarife amortisiert haben, eine Jahres-Heatmap nach Tagen, tägliche Tokens gestapelt nach Modell sowie der Anteil jedes Agenten." width="838">
</p>

| Dimension | Was du nachverfolgen kannst |
| --- | --- |
| **Zeitraum** | Heute, die letzten 7, 30 oder 90 Tage oder ein ganzes Jahr. Jeder Token bleibt auf deinem Computer. |
| **Agenten&nbsp;&amp;&nbsp;Modelle** | Anteil, Tokens und Kosten jedes Agenten sowie die dahinterliegenden Modelle. |
| **Sitzungen&nbsp;&amp;&nbsp;Züge** | Die Tokens einer Sitzung inklusive des Anteils ihrer Sub-Agenten, Kontextauslastung und Cache-Treffer. |
| **Kosten&nbsp;&amp;&nbsp;Tarife** | Eine Schätzung zu Listenpreisen und was die Nutzung jedes Tarifs zu API-Preisen kosten würde. |

## Geringer Ressourcenverbrauch.

**Ein HUD läuft den ganzen Tag – deshalb gehört Leichtgewichtigkeit zum Erlebnis.** Gemessen im Leerlauf auf einem echten Mac, nicht bloß behauptet:

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>ca. 7 %</h3>eines CPU-Kerns</td>
    <td align="center" width="33%"><h3>ca. 240 MB</h3>Arbeitsspeicher</td>
    <td align="center" width="33%"><h3>ca. 0,1 Wh</h3>über einen 8-Stunden-Tag</td>
  </tr>
</table>

Entwickelt mit Tauri 2: ein Rust-Kern, eine React-Oberfläche und eine schlanke native Schicht für jedes Betriebssystem. Heute für macOS und Windows; Linux in der Vorschau. [So wird gemessen](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Deine Agenten, überall wo du bist.** Im selben Netzwerk ist alles mit ✓ markierte kostenlos. Remote bringt es über deine eigene iCloud in jedes Netzwerk und fügt alles mit ★ markierte hinzu.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Kontingente, Guthaben, Token-Statistiken und Sitzungen | ✓ | ✓ |
| Unterhaltungen und Nachrichten an deine Agenten | ★ | ★ |
| Tool-Aufrufe, Rückfragen und Pläne | ★ | ★ |
| Eine eingesprochene Notiz, die eine neue Sitzung startet | ★ | ★ |
| Benachrichtigungen und Live-Aktivitäten | ★ | ★ |

<sub>✓ Kostenlos nutzbar · ★ Erfordert ein Abo</sub>

**Im App Store ansehen**, direkt in der iPhone-App: [Festlandchina](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [International](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Deine Daten bleiben sicher.

- **Auf deinem Computer gelesen**: die Aufzeichnungen, die deine Agenten ohnehin lokal speichern. Der Nutzungsverlauf bleibt in einer lokalen Datenbank.
- **Beim jeweiligen Anbieter gelesen**: Kontingente und Guthaben über die bestehende Anmeldung des Agenten. Kein Lesevorgang sendet eine Nachricht an ein Modell.
- **Hochgeladen**: nichts – bei einem Build aus diesem Quellcode.

Was das Release an dein iPhone und deine Apple Watch sendet und wie es verschlüsselt ist: [deine Daten](docs/data.md).

## Community

Fragen, Ideen und Fehlerberichte sind herzlich willkommen auf [Discord](https://discord.gg/cpTPDgWwXR), auf [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), in der WeChat-Gruppe oder in den [Issues](https://github.com/jazzenchen/agent-hud-open/issues).

Mit WeChat scannen, um **Agent Hud 交流 02** beizutreten.

<p><img src="docs/art/wechat-group.png" alt="QR-Code für die WeChat-Gruppe Agent Hud 交流 02" width="220"></p>

Gültig bis 31. Dezember 2026 (chinesische Zeit). Falls der Code abläuft oder die Gruppe voll ist, findest du mich auf Discord.

## Mehr

[Demnächst](docs/roadmap.md) · [Häufige Fragen](docs/common-questions.md) · [Aus dem Quellcode bauen](docs/build-from-source.md) · [Dokumentation](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [WeChat-Gruppe](#community) · [Apache-2.0](LICENSE)

## Star-Verlauf

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star-Verlauf-Diagramm" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
