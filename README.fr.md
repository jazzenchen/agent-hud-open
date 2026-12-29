<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>Un seul établi pour tous vos agents IA.</strong><br>
  Sur votre écran. Sur votre téléphone. À votre poignet.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Télécharger Agent HUD pour Mac" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store : iPhone et Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Compiler Agent HUD depuis les sources" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Site web</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#communauté">Groupe WeChat</a> · <a href="#agents-pris-en-charge">Agents pris en charge</a> · <a href="docs/README.md">Documentation</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <strong>Français</strong> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="La page d'Agent HUD dans une fenêtre de navigateur à l'adresse locale de cet ordinateur. À gauche, les sessions de la machine regroupées par projet, chacune avec le logo de son agent, une session lancée depuis une autre imbriquée dessous, et deux marquées « 1 waiting ». Au centre, une conversation Claude Code demandant d'exécuter les tests de paiement avec les boutons Refuser et Autoriser, et sous la zone de réponse les sélecteurs de modèle, de réflexion et de permissions. À droite, l'onglet Chronologie : les tours de la session sur une ligne et ses échanges avec d'autres agents en branches, avec un +2 là où plusieurs branches sont repliées. En bas à gauche, le quota ou le solde de chaque agent." width="838"><br>
  <sub>Les sessions de tous vos agents sur une seule page, servie par votre propre ordinateur · Données d'exemple</sub>
</p>

Vos agents travaillent sur votre ordinateur. Agent HUD les rassemble au même endroit : voyez qui travaille et qui attend, reprenez une conversation, prenez la décision suivante. À votre bureau comme après l'avoir quitté.

## Installation

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, avec Homebrew
npx @agenthud/install                            # Mac, Windows ou Linux, avec Node.js
```

Ou téléchargez la [version prête à l'emploi](https://agenthud.app/mac). Si Agent HUD vous est utile, une étoile aide d'autres personnes à le découvrir.

## Un seul établi, dans n'importe quel navigateur.

**Toutes vos sessions, au même endroit.** La [version prête à l'emploi](https://agenthud.app/mac) sert la page ci-dessus directement depuis votre ordinateur. Ouvrez-la sur cette machine, ou depuis un téléphone, une tablette ou un autre ordinateur sur le même réseau.

- **Voyez qui attend** : chaque session, regroupée par projet, avec l'icône de son agent.
- **Approuvez sur place** : autorisez ou refusez un appel d'outil, répondez à une question, envoyez un message ou démarrez une nouvelle session.
- **Suivez l'avancement** : le plan au fil de sa progression, et ce que l'agent a modifié dans chaque fichier.

## Sur votre écran.

**Vos agents, d'un coup d'œil.** Le bord de votre écran vous indique qui est encore occupé, qui a terminé et qui vous attend.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Aperçu d'Agent HUD au niveau de l'encoche d'un MacBook. Le halo respire en segments de quota rouges, jaunes et verts. Un survol ouvre le panneau avec les quotas de Claude et Codex, un solde DeepSeek, les tokens des dernières 24 heures et les sessions ; un clic affiche les rythmes de consommation de Claude. Claude demande ensuite à lancer la suite de tests, reçoit « Autoriser une fois », et sa réponse arrive sous forme de rappel « Nouvelle réponse » proposant « Retourner à la session »." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Aperçu du mode Simple sur le bord gauche d'un écran. Cinq logos d'agents s'affichent dans des anneaux de quota, puis montrent des pourcentages et un solde. Survoler un logo affiche les quotas de cet agent sur une ligne, et un clic ouvre la carte de Claude avec ses limites, ses rythmes de consommation et les barres de tokens sur 24 heures. Une demande d'autorisation est acceptée avec « Autoriser une fois », un rappel « Nouvelle réponse » s'ouvre avec « Retourner à la session », puis le HUD est déplacé vers le bord supérieur avant de revenir." width="380"><br>
  <sub>Mode Encoche au niveau de l'encoche du MacBook · Mode Simple sur n'importe quel bord d'écran · Données d'exemple</sub>
</p>

- **Halo** : une couleur par agent, basée sur son quota le plus consommé. Vert, jaune à partir de 70 %, rouge à partir de 90 %.
- **Survol** : les quotas avec leur heure de réinitialisation, les soldes, les tokens des dernières 24 heures et les sessions.
- **Demandes** : approuvez, refusez ou répondez directement dans le HUD, puis revenez à la session en un clic.

## Sur votre téléphone.

**Avancez même quand une décision s'impose.** Sur iPhone, suivez l'avancement, lisez les réponses et poursuivez la conversation. Lorsqu'un agent atteint un point que vous seul pouvez trancher, répondez-lui directement depuis votre téléphone.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD sur iPhone. Accueil : limite hebdomadaire de Claude et une demande en attente d'approbation. Sessions : tokens du jour et sessions par projet, avec une session lancée depuis une autre affichée dessous. Page d'une session avec ses onglets Conversation, Chronologie, Tâches et Modifications, ainsi que la demande dans la conversation." width="838">
</p>

## À votre poignet.

**Lancez depuis le poignet, continuez sur iPhone.** Levez le poignet, dictez une idée, et elle devient une session sur le Mac resté chez vous. La réponse revient sur votre montre.

<p align="center">
  <img src="docs/art/watch.png" alt="Quatre écrans d'Apple Watch : enregistrement d'une nouvelle note ; texte de la note avec le bouton Envoyer à un agent ; choix Envoyer à Claude ou Codex ; la note marquée Codex a répondu." width="838"><br>
  <sub>Une note dictée sur Apple Watch devient une session Codex sur le Mac · En dehors de chez vous, le téléphone et la montre nécessitent <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## Laissez vos agents communiquer entre eux.

**Poursuivre une conversation.** Lorsqu'Agent HUD gère une session Claude Code ou Codex compatible, vous pouvez choisir le modèle et l'effort de raisonnement pour le tour suivant. **Rendre la main** tente de rouvrir le client d'origine. Si Claude Desktop attend votre premier message, les messages d'agents mis en file d'attente suivent ce premier tour.

**Des messages qui vous attendent.** Mettez un message en file d'attente pour la session d'origine, consultez la conversation ou envoyez-le dans une nouvelle session sans son historique. **Annuler l'envoi** interrompt toute nouvelle tentative de livraison par Agent HUD. Un message déjà accepté par le client peut tout de même s'exécuter.

**Vos agents utilisent aussi Agent HUD.** Grâce à son serveur MCP intégré, Claude Code peut demander à une session Codex de relire une modification et recevoir la réponse, ou démarrer une nouvelle session pour lui confier une tâche.

- **Un message, pas toute la conversation** : seul ce que l'agent écrit est transmis. Le projet lui-même sert de contexte partagé.
- **Façonnez votre propre interface** : dites à un agent l'apparence que vous souhaitez pour le HUD, consultez l'aperçu et validez avec **Enregistrer**.

[Messagerie entre agents](https://agenthud.app/docs/en/mcp/messaging/)

## Agents pris en charge

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Les logos des agents pris en charge par Agent HUD, alignés sur une rangée. Une vague les parcourt : chaque logo s'éveille en robot et se met au travail, certains sautillent avec un point d'exclamation pour demander une approbation, puis ils sourient une fois terminé et redeviennent des logos." width="840">
  </picture>
</p>

Installez les agents que vous souhaitez suivre et connectez-vous ; Agent HUD les détecte automatiquement. Ces quatre agents prennent tout en charge :

| Agent | Quota | Statut en direct | Approbations | Questions | Réponses | Retour en un clic | Messages entre agents |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Sur option | Sur option | Sur option | App | Sur option |
| **DeepSeek&nbsp;Harness** | Solde | ✓ | ✓ | ✓ | ✓ | Fenêtre | ✓ |

**Problème connu : Antigravity.** Les fonctions « Sur option » ci-dessus sont désactivées par défaut. Agent HUD peut fonctionner avec Antigravity de deux manières. Vous activez celle de votre choix manuellement dans **Réglages → Agents → Antigravity → Route**, après avoir pris connaissance des risques.

- **`agy`, la ligne de commande d'Antigravity (recommandé).** Les [conditions de Google](https://antigravity.google/terms) l'autorisent. Vous pouvez démarrer une session, lister les modèles, actualiser votre quota et envoyer des relances aux sessions CLI gérées par Agent HUD. Interagir avec Antigravity Desktop ou l'IDE nécessite le Language Server, même lorsque la conversation est inactive. `agy` présente un bug connu : depuis la version 1.5.17, une instance `agy` nouvellement lancée peut prendre le contrôle d'une conversation déjà exécutée par une autre instance `agy` ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), ce qui peut perturber votre travail et consommer du quota, parfois beaucoup. Nous l'avons reproduit en 1.5.18 et 1.5.21 sans trouver de moyen de l'empêcher de l'extérieur ; nous conseillons donc de n'utiliser cette voie que lorsqu'aucune autre session CLI Antigravity n'est active.
- **Le serveur de langage local d'Antigravity.** Il active toutes les fonctions « Sur option » ci-dessus, y compris dans l'application de bureau. Le support Google a indiqué que les applications tierces [ne doivent jamais appeler cette interface interne](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), et les conditions de Google n'autorisent que les interfaces prises en charge, précisant qu'une infraction peut entraîner la suspension de votre accès à Antigravity (avec possibilité de recours). Nous recommandons plutôt `agy`.

Quelle que soit la voie choisie (ou sans aucune), le retour en un clic ouvre Antigravity ou le dossier de la session, pas la conversation exacte, et Agent HUD ne lit jamais les identifiants enregistrés d'Antigravity. Sans aucune voie activée, les sessions, les tokens, le statut en direct et le quota issu de la ligne d'état du CLI fonctionnent tout de même ; sous Windows, où la ligne d'état ne peut pas être installée, le quota nécessite l'une des deux voies. En savoir plus : [notre question à Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) et [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>Les 25 autres agents et les fonctions prises en charge pour chacun</strong></summary>

| Agent | Tokens et sessions | Quota | Statut en direct | Approbations | Questions | Réponses | Retour en un clic | Tours et appels | Messages entre agents |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Solde | ✓ | ✓ | ✓ | ✓ | Fenêtre | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Sur option | Sur option | Sur option | App | ✓ | Sur option |
| **Gemini&nbsp;Desktop** | Sessions | Manuel |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limité |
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

Gemini Desktop sur macOS liste les conversations en cache par identifiant local et les ouvre dans Gemini. Un dossier de tâche local identifie une Task. Gemini chiffre les titres et les messages. L'option **Alertes de quota et d'approbation de Task** est désactivée par défaut. Activez-la dans Agent HUD sous **Réglages → Agents → Gemini Desktop** et accordez l'accès Accessibilité lorsqu'il est demandé. Pour lire le quota, ouvrez **Settings → Usage limits** dans l'interface anglaise de Gemini, puis actualisez dans Agent HUD. Le mode Code partage les sessions d'Antigravity et n'est compté qu'une seule fois sous Antigravity. Avec l'Accessibilité activée, le HUD vous avertit également des cartes d'autorisation de dossier Task visibles dans Gemini ; approuvez ou annulez dans Gemini.

Une messagerie marquée **Limité** signifie qu'un message n'est injecté qu'à la fin d'un tour de la session : une session inactive ne le reçoit pas tant que vous n'y lancez pas un nouveau tour.

**Kimi** : tant que l'application Kimi Code ou `kimi web` est ouverte, une session Kimi Code inactive reçoit un message immédiatement et les agents peuvent démarrer de nouvelles sessions Kimi Code. Cette option est activée par défaut ; désactivez le serveur KAP de Kimi Code dans **Réglages → Agents → Kimi Code** pour l'arrêter. Agent HUD utilise [KAP, le protocole documenté par Kimi pour les autres agents](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), et ne lance jamais Kimi Code de lui-même. Si l'option est désactivée ou Kimi Code fermé, un message n'entre qu'à la fin d'un tour de la session.

Également pris en charge : les quotas des forfaits **GLM Coding Plan**, **OpenCode Go**, **MiniMax** et **Volcengine Ark**. Qoder inclut Qoder CN et QoderWork, TRAE inclut TRAE CN, et Devin inclut le CLI et Devin Desktop. Les approbations de Codex CLI nécessitent d'approuver son hook dans Codex (l'application Codex ne requiert rien), les approbations et questions de DeepSeek Harness nécessitent le plugin d'Agent HUD (Réglages → Agents → DeepSeek), et les approbations comme le quota de Copilot s'activent séparément dans les Réglages. Les quotas de Qoder, WorkBuddy et TRAE s'affichent dès que vous vous connectez au site du fournisseur dans la fenêtre d'Agent HUD. TRAE ne remonte aucun token, seules ses sessions apparaissent, et il exécute les hooks d'Agent HUD une fois ses hooks globaux activés. Qoder n'enregistre les tokens — et donc ses tours — que pour un modèle utilisant votre propre clé ou avec `QODER_EXPOSE_TOKEN_USAGE` défini. Revenir directement à un panneau de terminal nécessite iTerm2, et Cursor ouvre la discussion d'un agent cloud mais uniquement le dossier d'une discussion locale. Le retour en un clic de DeepSeek Harness met au premier plan la fenêtre de son application de bureau sous macOS et Windows, sans ouvrir la session précise ; sous Windows, le lien nomme déjà la session en prévision de sa prise en charge par Harness. Un agent marqué Limité sous [Messages entre agents](https://agenthud.app/docs/en/mcp/messaging/) ne reçoit un message qu'à la fin d'un tour, pas à l'état inactif, et ne peut pas être démarré dans une nouvelle session ; seule une session interactive Qoder CLI accepte un message à l'état inactif. OpenCode 2, Qoder CN et QoderWork reçoivent des messages d'agents sans pouvoir en envoyer. Le quota de Factory Droid nécessite une clé API Factory, et les quotas de Devin proviennent du cache local de son CLI. Les tokens de Cursor proviennent de Cursor 3.27 ou ultérieur. Les bots de Grok Bot tournent sur les serveurs de Cursor, qui rapportent les tokens quotidiens de chaque bot ; un compte fusionné avec SuperGrok n'en rapporte aucun, donc seules ses sessions apparaissent. Le quota hebdomadaire de Grok Bot provient des mêmes serveurs lorsque Cursor est connecté au compte du Bot, sinon du cache propre au Bot, qui ne se met à jour qu'en cours d'utilisation. Un compte fusionné avec SuperGrok partage une limite hebdomadaire unique entre Cursor et Grok Bot, et le bloc Cursor l'affiche comme le fait Cursor.

</details>

## Maîtrisez votre consommation de tokens.

**Les quotas vous disent ce qu'il reste. La consommation de tokens montre comment ils ont été dépensés** : quels agents, quels modèles, quelles sessions, et comment cela a évolué dans le temps.

<p align="center">
  <img src="docs/art/statistics.png" alt="La fenêtre Statistiques sur un an : nombre de tokens, leur valeur au tarif catalogue API, combien de fois les abonnements ont été rentabilisés, une carte de chaleur jour par jour sur l'année, les tokens quotidiens empilés par modèle et la part de chaque agent." width="838">
</p>

| Axe | Ce que vous pouvez suivre |
| --- | --- |
| **Période** | Aujourd'hui, les 7, 30 ou 90 derniers jours, ou sur un an. Chaque token reste sur votre ordinateur. |
| **Agents&nbsp;et&nbsp;modèles** | La part, les tokens et le coût de chaque agent, ainsi que les modèles utilisés. |
| **Sessions&nbsp;et&nbsp;tours** | Les tokens d'une session avec la part de ses sous-agents, le remplissage du contexte et les succès de cache. |
| **Coût&nbsp;et&nbsp;forfaits** | Une estimation au tarif catalogue, et ce que coûterait l'usage de chaque forfait aux tarifs API. |

## Empreinte légère.

**Un HUD tourne toute la journée : rester léger fait partie de l'expérience.** Mesuré sur un vrai Mac au repos, pas simplement annoncé :

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>environ 7 %</h3>d'un cœur CPU</td>
    <td align="center" width="33%"><h3>environ 240 Mo</h3>de mémoire</td>
    <td align="center" width="33%"><h3>environ 0,1 Wh</h3>sur une journée de 8 heures</td>
  </tr>
</table>

Construit avec Tauri 2 : un cœur Rust, une interface React et une fine couche native pour chaque système. macOS et Windows aujourd'hui ; Linux en aperçu. [Méthode de mesure](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Vos agents, où que vous soyez.** Sur le même réseau, tout ce qui porte ✓ est gratuit. Remote étend l'accès à n'importe quel réseau via votre propre iCloud et ajoute ce qui porte ★.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Quotas, soldes, statistiques de tokens et sessions | ✓ | ✓ |
| Conversations et messages à vos agents | ★ | ★ |
| Appels d'outils, questions et plans | ★ | ★ |
| Note dictée transformée en nouvelle session | ★ | ★ |
| Alertes et Activités en direct | ★ | ★ |

<sub>✓ Utilisation gratuite · ★ Abonnement requis</sub>

**Voir dans l'App Store**, depuis l'application iPhone : [Chine continentale](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [International](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Protégez vos données.

- **Lu sur votre ordinateur** : uniquement les journaux que vos agents conservent déjà. L'historique d'utilisation reste dans une base de données locale.
- **Lu auprès de chaque fournisseur** : les quotas et les soldes, via la session déjà connectée de l'agent. Aucune lecture n'envoie de message à un modèle.
- **Envoyé à l'extérieur** : rien, depuis une compilation issue de ces sources.

Ce que la version distribuée envoie à votre iPhone et à votre Apple Watch, et comment c'est chiffré : [vos données](docs/data.md).

## Communauté

Questions, idées et signalements de bugs sont les bienvenus sur [Discord](https://discord.gg/cpTPDgWwXR), sur [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), dans le groupe WeChat ou dans les [issues](https://github.com/jazzenchen/agent-hud-open/issues).

Scannez avec WeChat pour rejoindre **Agent Hud 交流 02**.

<p><img src="docs/art/wechat-group.png" alt="QR code du groupe WeChat Agent Hud 交流 02" width="220"></p>

Valable jusqu'au 31 décembre 2026 (heure de Chine). Si le code expire ou si le groupe est complet, retrouvez-moi sur Discord.

## Plus

[Prochainement](docs/roadmap.md) · [Questions fréquentes](docs/common-questions.md) · [Compiler depuis les sources](docs/build-from-source.md) · [Documentation](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [Groupe WeChat](#communauté) · [Apache-2.0](LICENSE)

## Star History

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Graphique Star History" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
