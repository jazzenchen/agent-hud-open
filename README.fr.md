<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Coordonnez vos agents de programmation dans un même espace de travail et gérez sessions, autorisations et consommation sur tous vos appareils.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#installation"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#installation"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#applications-mobiles"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#applications-mobiles"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#extensions-de-navigateur"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Télécharger Agent HUD pour Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store : iPhone et Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Compiler Agent HUD depuis les sources" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="La page d'Agent HUD dans une fenêtre de navigateur à l'adresse locale de cet ordinateur. À gauche, les sessions de la machine regroupées par projet, chacune avec le logo de son agent, une session lancée depuis une autre imbriquée dessous, et deux marquées « 1 waiting ». Au centre, une conversation Claude Code demandant d'exécuter les tests de paiement avec les boutons Refuser et Autoriser, et sous la zone de réponse les sélecteurs de modèle, de réflexion et de permissions. À droite, l'onglet Chronologie : les tours de la session sur une ligne et ses échanges avec d'autres agents en branches, avec un +2 là où plusieurs branches sont repliées. En bas à gauche, le quota ou le solde de chaque agent." width="838"><br>
  <sub>Application de bureau · Sessions par projet, autorisation des outils et chronologie des réponses · Données de démonstration</sub>
</p>

<p align="center">
  <a href="#installation">Installation</a> · <a href="#consigne-dinstallation">Consigne d’installation</a> · <a href="#agents-pris-en-charge">Agents pris en charge</a> · <a href="https://agenthud.app">Site web</a> · <a href="https://agenthud.app/docs/en/">Documentation</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#communauté">Groupe WeChat</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <strong>Français</strong> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Installation

Installez Agent HUD sur l’ordinateur où s’exécutent les agents. Associez votre téléphone pour consulter les sessions et la consommation.

| Plateforme | Paquet | Configuration requise |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Puce Apple `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 ou ultérieur |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 ou 11, x64 |
| [Linux en préversion](https://agenthud.app/linux) | `.deb` ou `.AppImage` | x86_64. AppImage peut nécessiter FUSE 2. |
| [iPhone et Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Montre jumelée à l’iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | APK signé, mises à jour manuelles | Android 8.0 ou ultérieur |

Sur GitHub Releases, choisissez le paquet de bureau dans **Assets** et vérifiez son empreinte avec `SHA256SUMS` de la même version. Les paquets Windows et Linux ne sont pas signés. Android Beta dispose d’une page de préversion distincte.

### Installation en ligne de commande

Sous macOS, vous pouvez utiliser Homebrew.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Avec Node.js 20 ou ultérieur, le programme d’installation officiel choisit une version compatible, éventuellement bêta, et vérifie le fichier avant l’installation.

```sh
npx @agenthud/install
```

Conservez un seul emplacement par ordinateur. Au démarrage, Agent HUD inscrit le chemin de son exécutable dans les hooks des clients.

### Consigne d’installation

Confiez cette consigne en anglais à un agent autorisé à utiliser votre ordinateur. Elle couvre l’application et trois extensions Chrome. Retirez les extensions dont vous n’avez pas besoin.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Développer pour copier la consigne</summary>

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

[Premiers pas](https://agenthud.app/docs/en/getting-started/install/) · [Options d’installation](src/apps/installer/README.md) · [Compiler les sources](https://agenthud.app/docs/en/developers/build-and-release/)

**Code source** · La licence [Apache-2.0](LICENSE) couvre le moteur local, le HUD de bureau, le serveur MCP et le [protocole réseau local](https://agenthud.app/docs/en/developers/local-network-protocol/). La version distribuée inclut aussi l’espace de travail web, l’association d’ordinateurs et Agent HUD Remote.

## Communication

**Échanges et délégation entre agents**

Le serveur Model Context Protocol (MCP) intégré relie les sessions de différents clients. Un agent peut confier une tâche à une session existante ou en ouvrir une dans un dossier autorisé. Le destinataire travaille avec ses propres droits et dans son répertoire, puis répond au message initial.

<details>
<summary>Appels MCP et état de livraison</summary>

| Étape | Outil | Action |
| --- | --- | --- |
| Choisir l’ordinateur | `list_devices` | Conserver le même `device` pour les appels distants suivants. Facultatif en local. |
| Repérer le projet | `list_sessions` | Lister les sessions et les dossiers autorisés. |
| Déléguer | `send_message` / `start_session` | Utiliser une session existante ou nouvelle et conserver l’identifiant du message. |
| Répondre | `reply_message` | Associer le résultat à l’identifiant initial. |
| Vérifier | `get_message` | Consulter l’état et récupérer la réponse. |

La livraison, l’exécution et la réponse sont distinctes. Une tâche livrée peut encore attendre. En cas de délai dépassé, vérifiez son état avant de réessayer.

Dans **Réglages → Agents → Messages entre agents**, définissez les réponses attendues, le traitement des messages en cours de tour et les dossiers de démarrage.

[Livraison et accusés de réception](https://agenthud.app/docs/en/mcp/messaging/) · [Guide MCP](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Association et accès à distance**

Les sessions et fichiers restent sur l’ordinateur qui exécute les agents. Gardez-le éveillé avec Agent HUD ouvert.

| Accès | Connexion | Conditions |
| --- | --- | --- |
| Espace web | Réseau local ou Tailscale | Gratuit. Autorisez chaque navigateur. |
| Entre ordinateurs | Réseau local ou Tailscale | Après association, consultation des sessions et délégation réciproques gratuites |
| iPhone et Apple Watch | Même réseau | Résumé des sessions et consommation gratuits |
| Android Beta | Même réseau local de confiance | Association par code QR et synchronisation des sessions et de la consommation |
| Relais Agent HUD ou iCloud | Internet | Une place Remote par ordinateur |

Activez **Réglages → À distance → Autoriser l’accès au réseau local** pour les connexions directes. La désactivation arrête les accès directs par réseau local et Tailscale ainsi que le serveur web local. Les associations, iCloud et le relais restent disponibles.

<details>
<summary>Autoriser un navigateur</summary>

1. Dans **Réglages → Workbench → Navigateur → Connecter un autre navigateur**, choisissez une connexion puis **Afficher le lien**.
2. Ouvrez le lien dans le navigateur voulu ou scannez le code avec le téléphone.
3. Comparez les six chiffres. S’ils concordent, sélectionnez **Autoriser** sur l’ordinateur.

La page locale utilise HTTP. Réservez-la aux réseaux de confiance. Aucune extension Chrome n’est nécessaire.

</details>

### Associer deux ordinateurs

Dans **Réglages → À distance**, copiez le lien **Computer link** puis collez-le sur le second ordinateur dans les cinq minutes pour établir la connexion. Le lien est à usage unique. Son expiration ne révoque pas l’association. N’associez que des appareils de confiance. Retirez-les dans **Réglages → À distance → Appareils**.

### Applications mobiles

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Sessions" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Conversation" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Statistiques" width="32%"><br>
  <sub>iPhone · Sessions · Conversation · Statistiques · Données de démonstration</sub>
</p>

**iPhone et Apple Watch** Un Mac et un iPhone utilisant le même compte Apple peuvent se connecter automatiquement. Sinon, choisissez **Réglages → À distance → Connecter un téléphone → Afficher le code QR**, scannez le code dans Agent HUD sur l’iPhone et confirmez sur l’ordinateur. La montre utilise l’iPhone jumelé. [App Store (Chine continentale)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (États-Unis)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** Au premier lancement, l’application affiche des données de démonstration. Sur le même réseau local de confiance, scannez le code de l’ordinateur dans **Réglages → Connexions → Scanner pour ajouter un ordinateur**. Les données réelles remplacent les exemples. Les sessions, la consommation et les widgets sont alors disponibles.

### Agent HUD Remote

Attribuez une place Remote à chaque ordinateur. Selon le [client](#agents-pris-en-charge), l’iPhone et l’Apple Watch permettent de lire les conversations, d’écrire, de traiter les demandes et de recevoir alertes et activités en direct.

<details>
<summary>Attribuer une place et tester l’accès</summary>

1. Abonnez-vous sur l’iPhone ou saisissez votre clé de licence dans **Réglages → Abonnement** sur l’ordinateur.
2. Activez **Utiliser une place pour cet ordinateur** dans **Réglages → À distance**. Sur Mac, vous pouvez choisir **Utiliser iCloud en priorité**. Le relais peut servir aux mises à jour en direct, aux transferts de fichiers ou en cas d’indisponibilité d’iCloud.
3. Passez aux données mobiles sur l’iPhone et vérifiez les sessions récentes et l’heure de mise à jour.

</details>

## Continuity

**Reprise de session, restitution et autorisations**

Ouvrez la même session sur ordinateur, dans le navigateur ou sur un mobile autorisé. Vérifiez la commande et le répertoire d’un test sur votre téléphone avant de l’autoriser ou de le refuser. Sur ordinateur, la chronologie conserve messages, demandes d’outils et modifications de fichiers.

| Action | Effet |
| --- | --- |
| Reprise automatique | Avec **Réglages → Workbench → Auto take over on send**, vos messages reprennent une session Claude Code ou Codex inactive ou en veille. Les échanges entre agents ne déclenchent pas cette reprise. |
| Continuer | Conservez le contexte et choisissez le modèle et l’effort de raisonnement du prochain tour. |
| Restitution | Après le délai d’inactivité défini, Agent HUD libère la session et tente de la rouvrir dans l’application ou le terminal d’origine. |
| Annuler l’envoi | Les tentatives suivantes cessent. Une tâche déjà reçue peut encore s’exécuter. |

Claude Desktop garde les messages des agents en attente jusqu’à la fin du premier tour. Un message non livré peut attendre ou être transféré à une nouvelle session sans historique.

<p align="center">
  <img src="docs/art/watch.png" alt="Quatre écrans d'Apple Watch : enregistrement d'une nouvelle note ; texte de la note avec le bouton Envoyer à un agent ; choix Envoyer à Claude ou Codex ; la note marquée Codex a répondu." width="838"><br>
  <sub>Dictez une tâche sur l’Apple Watch, envoyez-la à Codex sur Mac et poursuivez sur l’iPhone</sub>
</p>

## Observability

**État des sessions, quotas et coûts**

Le HUD affiche les sessions actives, demandes et réponses au bord de l’écran. Survolez-le pour voir les quotas, réinitialisations, soldes et tokens des dernières 24 heures. Les clients compatibles permettent de répondre et d’autoriser les outils dans le HUD.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Aperçu d'Agent HUD au niveau de l'encoche d'un MacBook. Le halo respire en segments de quota rouges, jaunes et verts. Un survol ouvre le panneau avec les quotas de Claude et Codex, un solde DeepSeek, les tokens des dernières 24 heures et les sessions ; un clic affiche les rythmes de consommation de Claude. Claude demande ensuite à lancer la suite de tests, reçoit « Autoriser une fois », et sa réponse arrive sous forme de rappel « Nouvelle réponse » proposant « Retourner à la session »." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Aperçu du mode Simple sur le bord gauche d'un écran. Cinq logos d'agents s'affichent dans des anneaux de quota, puis montrent des pourcentages et un solde. Survoler un logo affiche les quotas de cet agent sur une ligne, et un clic ouvre la carte de Claude avec ses limites, ses rythmes de consommation et les barres de tokens sur 24 heures. Une demande d'autorisation est acceptée avec « Autoriser une fois », un rappel « Nouvelle réponse » s'ouvre avec « Retourner à la session », puis le HUD est déplacé vers le bord supérieur avant de revenir." width="380"><br>
  <sub>Encoche du MacBook et mode flottant au bord de l’écran · Données de démonstration</sub>
</p>

La couleur suit le quota le plus entamé de chaque agent. Par défaut, elle passe au jaune à 70 % et au rouge à 90 %.

### Statistiques de consommation

<p align="center">
  <img src="docs/art/statistics.png" alt="La fenêtre Statistiques sur un an : nombre de tokens, leur valeur au tarif catalogue API, combien de fois les abonnements ont été rentabilisés, une carte de chaleur jour par jour sur l'année, les tokens quotidiens empilés par modèle et la part de chaque agent." width="838">
</p>

| Vue | Indicateurs |
| --- | --- |
| Période | Aujourd’hui, 7, 30 ou 90 derniers jours, ou un an |
| Agent et modèle | Tokens, part du total et coût estimé |
| Sessions et tours | Tokens de la session principale et des sous-agents, contexte utilisé et accès au cache |
| Abonnement | Comparaison du prix de l’abonnement et du coût aux tarifs publics de l’API |

Ces estimations dépendent des tarifs et relevés disponibles. La facture du fournisseur fait foi.

## Extensibility

**Extensions, plugins locaux et abonnements aux événements**

### Extensions de navigateur

Les extensions Chrome utilisent Native Messaging pour synchroniser les sessions web, envoyer des messages, ouvrir des conversations, interrompre la génération et retrouver l’onglet d’origine. L’hôte intégré dispense d’installer un pont Node.js.

| Extension et sources | Site | Identifiant Chrome |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (Dot inclus) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Installation et vérification</summary>

1. Dans chaque dépôt, sélectionnez **Code → Download ZIP** et conservez le dossier extrait à un emplacement fixe.
2. Dans `chrome://extensions`, activez le **Mode développeur**, puis **Charger l’extension non empaquetée**. Sélectionnez le dossier `extension/` contenant `manifest.json` et vérifiez l’identifiant.
3. Dans **Agent HUD → Réglages → Expérimental → Agents personnalisés → Agent plugins**, choisissez **Actualiser**, puis activez le plugin.
4. Connectez-vous au site et rechargez la conversation. Vérifiez que la session ouvre le bon onglet. En cas d’absence, vérifiez le profil Chrome utilisé.

</details>

### Interfaces de développement

| Interface | Fonction | Référence |
| --- | --- | --- |
| Plugins d’agents | Publier l’état des sessions et des tours, recevoir des tâches et renvoyer les résultats. Test hors ligne avec `npm run mock`. | [Exemple Pi](examples/pi-agent/README.md) |
| Événements | Choisir les événements dans **Réglages → Expérimental → Plugins personnalisés** et les recevoir par commande locale ou webhook. | [Protocole et journal](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| Outils HUD | Modifier la disposition, les composants et les vues via MCP. Prévisualiser puis enregistrer. | [Documentation MCP](https://agenthud.app/docs/en/mcp/) |

## Agents pris en charge

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Les logos des agents pris en charge par Agent HUD, alignés sur une rangée. Une vague les parcourt : chaque logo s'éveille en robot et se met au travail, certains sautillent avec un point d'exclamation pour demander une approbation, puis ils sourient une fois terminé et redeviennent des logos." width="840">
  </picture>
</p>

Agent HUD détecte les clients installés. Voici les principales intégrations. Le tableau complet précise les autres clients et leurs limites.

| Agent | Quota | Statut en direct | Approbations | Questions | Réponses | Retour en un clic | Messages entre agents |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Sur option | Sur option | Sur option | App | Sur option |
| **DeepSeek&nbsp;Harness** | Solde | ✓ | ✓ | ✓ | ✓ | Fenêtre | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Connexions et autorisations d’Antigravity</summary>

Agent HUD gère ses propres sessions en ligne de commande avec `agy`. Sous **Réglages → Agents → Antigravity**, vérifiez séparément les autorisations pour les messages des autres agents et pour le serveur de langage local.

- **`agy`, la ligne de commande d'Antigravity (recommandé).** Les [conditions de Google](https://antigravity.google/terms) l'autorisent. Vous pouvez démarrer une session, lister les modèles, actualiser votre quota et envoyer des relances aux sessions CLI gérées par Agent HUD. Interagir avec Antigravity Desktop ou l'IDE nécessite le Language Server, même lorsque la conversation est inactive. Les anciennes versions d’`agy` peuvent [perturber une session en cours](https://github.com/google-antigravity/antigravity-cli/issues/1884) et consommer davantage de quota. Agent HUD conserve ses sessions dans un dossier distinct. [Essais avec les versions 1.5.22 et 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Le serveur de langage local d'Antigravity.** Il active toutes les fonctions « Sur option » ci-dessus, y compris dans l'application de bureau. Le support Google a indiqué que les applications tierces [ne doivent jamais appeler cette interface interne](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), et les conditions de Google n'autorisent que les interfaces prises en charge, précisant qu'une infraction peut entraîner la suspension de votre accès à Antigravity (avec possibilité de recours). Nous recommandons plutôt `agy`.

Quelle que soit la voie choisie (ou sans aucune), le retour en un clic ouvre Antigravity ou le dossier de la session, pas la conversation exacte, et Agent HUD ne lit jamais les identifiants enregistrés d'Antigravity. Sans aucune voie activée, les sessions, les tokens, le statut en direct et le quota issu de la ligne d'état du CLI fonctionnent tout de même. En savoir plus : [notre question à Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) et [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Tableau complet et limites par client</summary>

| Agent | Tokens et sessions | Quota | Statut en direct | Approbations | Questions | Réponses | Retour en un clic | Tours et appels | Messages entre agents |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Solde | ✓ | ✓ | ✓ | ✓ | Fenêtre | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Sur option | Sur option | Sur option | App | ✓ | Sur option |
| **Gemini&nbsp;Desktop** | Sessions | Manuel |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limité |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Projet | Limité | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | Sessions | ✓ | ✓ |  |  | ✓ |  |  | Limité |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Limité |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Limité |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Limité |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**Limites de livraison**

Un agent marqué Limité sous [Messages entre agents](https://agenthud.app/docs/en/mcp/messaging/) ne reçoit un message qu'à la fin d'un tour, pas à l'état inactif, et ne peut pas être démarré dans une nouvelle session ; seule une session interactive Qoder CLI accepte un message à l'état inactif. OpenCode 2, Qoder CN et QoderWork reçoivent des messages d'agents sans pouvoir en envoyer.

**Configuration des clients**

| Client | Conditions et limites |
| --- | --- |
| Codex | Vérifiez le chemin du hook dans Codex CLI et approuvez-le pour traiter les demandes. |
| DeepSeek Harness | Installez le plugin dans **Réglages → Agents → DeepSeek** pour les demandes et questions. Sous macOS et Windows, le retour active la fenêtre existante. |
| Gemini Desktop | Gemini Desktop sur macOS liste les conversations en cache par identifiant local et les ouvre dans Gemini. Un dossier de tâche local identifie une Task. Gemini chiffre les titres et les messages. Le mode Code partage les sessions d'Antigravity et n'est compté qu'une seule fois sous Antigravity. |
| Kimi Code | Tant que l'application Kimi Code ou `kimi web` est ouverte, une session Kimi Code inactive reçoit un message immédiatement et les agents peuvent démarrer de nouvelles sessions Kimi Code. Cette option est activée par défaut ; désactivez le serveur KAP de Kimi Code dans **Réglages → Agents → Kimi Code** pour l'arrêter. Agent HUD utilise [KAP, le protocole documenté par Kimi pour les autres agents](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), et ne lance jamais Kimi Code de lui-même. Si l'option est désactivée ou Kimi Code fermé, un message n'entre qu'à la fin d'un tour de la session. |
| GitHub Copilot CLI | Activez séparément les autorisations et la consultation du quota. |
| Cursor | Les tokens de Cursor proviennent de Cursor 3.27 ou ultérieur. Revenir directement à un panneau de terminal nécessite iTerm2, et Cursor ouvre la discussion d'un agent cloud mais uniquement le dossier d'une discussion locale. |
| Grok Build | Sous macOS, ouvrez Grok Build pour lancer ou reprendre une conversation écrite dans Agent HUD. Les nouvelles conversations peuvent être absentes de la barre latérale de la version classique de la fenêtre Agents Window. |
| Qoder, WorkBuddy, TRAE | Les quotas de Qoder, WorkBuddy et TRAE s'affichent dès que vous vous connectez au site du fournisseur dans la fenêtre d'Agent HUD. TRAE ne remonte aucun token, seules ses sessions apparaissent, et il exécute les hooks d'Agent HUD une fois ses hooks globaux activés. Qoder n'enregistre les tokens — et donc ses tours — que pour un modèle utilisant votre propre clé ou avec `QODER_EXPOSE_TOKEN_USAGE` défini. |
| Factory Droid, Devin | Le quota de Factory Droid nécessite une clé API Factory, et les quotas de Devin proviennent du cache local de son CLI. |
| Grok Bot | Les bots de Grok Bot tournent sur les serveurs de Cursor, qui rapportent les tokens quotidiens de chaque bot ; un compte fusionné avec SuperGrok n'en rapporte aucun, donc seules ses sessions apparaissent. Le quota hebdomadaire de Grok Bot provient des mêmes serveurs lorsque Cursor est connecté au compte du Bot, sinon du cache propre au Bot, qui ne se met à jour qu'en cours d'utilisation. Un compte fusionné avec SuperGrok partage une limite hebdomadaire unique entre Cursor et Grok Bot, et le bloc Cursor l'affiche comme le fait Cursor. |

L'option **Alertes de quota et d'approbation de Task** est désactivée par défaut. Activez-la dans Agent HUD sous **Réglages → Agents → Gemini Desktop** et accordez l'accès Accessibilité lorsqu'il est demandé. Pour lire le quota, ouvrez **Settings → Usage limits** dans l'interface anglaise de Gemini, puis actualisez dans Agent HUD. Avec l'Accessibilité activée, le HUD vous avertit également des cartes d'autorisation de dossier Task visibles dans Gemini ; approuvez ou annulez dans Gemini.

Également pris en charge : les quotas des forfaits **GLM Coding Plan**, **OpenCode Go**, **MiniMax** et **Volcengine Ark**. Qoder inclut Qoder CN et QoderWork, TRAE inclut TRAE CN, et Devin inclut le CLI et Devin Desktop.

</details>

## Communauté

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Contribuer](CONTRIBUTING.md)

Indiquez le système, les versions de l’application et du client et les étapes de reproduction. Retirez clés, codes d’association et conversations privées des captures et journaux.

### Groupe WeChat · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Groupe WeChat · QR" width="232"></p>

Code valable jusqu’au 7 janvier 2027 (heure de Pékin). S’il a expiré ou si le groupe est complet, utilisez Discord.

[Feuille de route](https://agenthud.app/docs/en/help/coming-soon/) · [Questions fréquentes](https://agenthud.app/docs/en/help/compare/) · [Documentation technique](https://agenthud.app/docs/en/developers/architecture/) · [Versions](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Historique des étoiles

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
