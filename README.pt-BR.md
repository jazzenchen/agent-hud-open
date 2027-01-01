<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Coordene seus agentes de programação em um só espaço de trabalho e gerencie sessões, aprovações e consumo em vários dispositivos.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#instalação"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#instalação"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#aplicativos-móveis"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#aplicativos-móveis"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#extensões-do-navegador"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Baixar Agent HUD para Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone e Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Compilar Agent HUD a partir do código-fonte" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Página do Agent HUD em uma janela de navegador no endereço do próprio computador. À esquerda, as sessões do computador agrupadas por projeto, cada uma com o logotipo do seu agente, uma sessão iniciada a partir de outra listada logo abaixo dela e duas marcadas com 1 aguardando. No centro, uma conversa do Claude Code com uma solicitação para executar os testes de checkout e seus botões Recusar e Permitir e, abaixo da caixa de resposta, as opções de modelo, raciocínio e permissão. À direita, a aba Linha do tempo: os turnos da sessão em uma única linha e suas mensagens com outros agentes ramificando-se a partir dela, com um +2 onde mais ramificações estão recolhidas juntas. No canto inferior esquerdo, a cota ou o saldo de cada agente." width="838"><br>
  <sub>Versão para computador · Sessões por projeto, aprovação de ferramentas e linha do tempo das respostas · Dados de exemplo</sub>
</p>

<p align="center">
  <a href="#instalação">Instalação</a> · <a href="#prompt-de-instalação">Prompt de instalação</a> · <a href="#agentes-compatíveis">Agentes compatíveis</a> · <a href="https://agenthud.app">Site</a> · <a href="https://agenthud.app/docs/en/">Documentação</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#comunidade">Grupo no WeChat</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <strong>Português (Brasil)</strong> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Instalação

Instale o Agent HUD no computador em que os agentes são executados. Emparelhe o celular para acompanhar sessões e consumo.

| Plataforma | Pacote | Requisitos |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Chip da Apple `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 ou posterior |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 ou 11, x64 |
| [Linux em prévia](https://agenthud.app/linux) | `.deb` ou `.AppImage` | x86_64. O AppImage pode exigir FUSE 2. |
| [iPhone e Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Relógio emparelhado com o iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | APK assinado, atualizações manuais | Android 8.0 ou posterior |

Os links para computador abrem o GitHub Releases. Escolha o pacote em **Assets** e confira o arquivo com o `SHA256SUMS` da mesma versão. Os pacotes para Windows e Linux não têm assinatura. O Android Beta tem sua própria página de pré-lançamento.

### Instalação pelo terminal

No macOS, você pode usar o Homebrew.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Com Node.js 20 ou posterior, o instalador oficial seleciona uma versão compatível, que pode ser beta, e verifica o arquivo antes da instalação.

```sh
npx @agenthud/install
```

Mantenha uma única instalação por computador. Ao iniciar, o Agent HUD registra o caminho do executável nos hooks dos clientes.

### Prompt de instalação

Envie estas instruções em inglês a um agente de programação com acesso ao computador. Elas abrangem o aplicativo e três extensões do Chrome. Retire as extensões que não quiser instalar.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Expandir para copiar o prompt</summary>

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

[Instalação e primeira sessão](https://agenthud.app/docs/en/getting-started/install/) · [Opções do instalador](src/apps/installer/README.md) · [Compilar o código-fonte](https://agenthud.app/docs/en/developers/build-and-release/)

**Código aberto** · A licença [Apache-2.0](LICENSE) cobre o mecanismo local, o HUD para computador, o servidor MCP e o [protocolo de rede local](https://agenthud.app/docs/en/developers/local-network-protocol/). A versão distribuída também oferece o espaço de trabalho web, o emparelhamento de computadores e o Agent HUD Remote.

## Communication

**Mensagens e delegação de tarefas**

O servidor integrado do Model Context Protocol (MCP) conecta sessões de clientes diferentes. Um agente pode enviar uma tarefa a uma sessão existente ou criar outra em uma pasta permitida. O destinatário trabalha no próprio diretório com suas permissões e responde à mensagem original.

<details>
<summary>Chamadas MCP e status da entrega</summary>

| Etapa | Ferramenta | Ação |
| --- | --- | --- |
| Escolher computador | `list_devices` | Use o mesmo `device` nas próximas chamadas remotas. Em chamadas locais, ele é opcional. |
| Localizar projeto | `list_sessions` | Consulte sessões e pastas permitidas. |
| Delegar | `send_message` / `start_session` | Escolha uma sessão existente ou nova e guarde o ID da mensagem. |
| Responder | `reply_message` | Associe o resultado ao ID original. |
| Consultar | `get_message` | Verifique o status e recupere a resposta. |

Entrega, execução e resposta têm estados independentes. Uma tarefa entregue pode estar na fila. Se o tempo de espera se esgotar, confira a mensagem original antes de tentar de novo.

Em **Ajustes → Agentes → Mensagens entre agentes**, configure a solicitação de respostas, a entrega durante um turno e as pastas para novas sessões.

[Entrega e confirmação](https://agenthud.app/docs/en/mcp/messaging/) · [Guia de MCP](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Emparelhamento e acesso remoto**

As sessões e os arquivos ficam no computador que executa os agentes. Mantenha-o ativo com o Agent HUD aberto.

| Acesso | Conexão | Condições |
| --- | --- | --- |
| Espaço web | LAN ou Tailscale | Grátis. Autorize cada navegador. |
| Entre computadores | LAN ou Tailscale | Após o emparelhamento, ambos podem consultar sessões e delegar tarefas gratuitamente. |
| iPhone e Apple Watch | Mesma rede | Consumo e resumo das sessões gratuitos |
| Android Beta | Mesma LAN confiável | Emparelhamento por QR Code e sincronização de consumo e sessões |
| Retransmissão do Agent HUD ou iCloud | Internet | Uma vaga do Remote por computador |

Ative **Ajustes → Remoto → Permitir acesso pela rede local** para conexões diretas. Desativar essa opção interrompe o servidor web local e os acessos diretos por LAN e Tailscale. Os emparelhamentos, o iCloud e a retransmissão são mantidos.

<details>
<summary>Autorizar um navegador</summary>

1. Em **Ajustes → Workbench → Navegador → Conectar outro navegador**, escolha a conexão e selecione **Mostrar link**.
2. Abra o link no navegador desejado ou leia o código com a câmera do celular.
3. Compare os seis dígitos nas duas telas. Se coincidirem, selecione **Permitir** no computador.

A página local usa HTTP. Acesse apenas em redes confiáveis. A versão web dispensa extensões do Chrome.

</details>

### Emparelhar dois computadores

Em **Ajustes → Remoto**, copie o link **Computer link**. Cole no outro computador e conecte em até cinco minutos. O link só funciona uma vez. A expiração não desfaz o emparelhamento. Vincule apenas computadores confiáveis e remova-os em **Ajustes → Remoto → Dispositivos**.

### Aplicativos móveis

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Sessões" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Conversa" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Estatísticas de uso" width="32%"><br>
  <sub>iPhone · Sessões · Conversa · Estatísticas de uso · Dados de exemplo</sub>
</p>

**iPhone e Apple Watch** Mac e iPhone com a mesma Conta Apple podem se conectar automaticamente. Para emparelhar manualmente, selecione **Ajustes → Remoto → Conectar um celular → Mostrar código QR**, leia o código no Agent HUD do iPhone e confirme no computador. O Apple Watch usa o iPhone emparelhado. [App Store (China continental)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (EUA)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** O app abre com dados de exemplo. Na mesma LAN confiável, use **Ajustes → Conexões → Escanear para adicionar um computador** para ler o código do computador. Após o emparelhamento, o app mostra as sessões e o consumo reais e permite adicionar widgets à tela de início.

### Agent HUD Remote

Atribua uma vaga do Remote a cada computador. Conforme o [cliente](#agentes-compatíveis), use o iPhone e o Apple Watch para ler conversas, enviar mensagens, avaliar pedidos e receber alertas e Atividades ao Vivo.

<details>
<summary>Atribuir uma vaga e testar outra rede</summary>

1. Assine pelo iPhone ou insira uma chave de licença em **Ajustes → Assinatura** no computador.
2. Em **Ajustes → Remoto**, ative **Usar uma vaga para este computador**. No Mac, você pode escolher **Usar o iCloud primeiro**. Atualizações em tempo real e transferências de arquivos podem usar a retransmissão, assim como conexões quando o iCloud está indisponível.
3. Ative os dados celulares no iPhone e confira as sessões recentes e a hora da atualização.

</details>

## Continuity

**Controle da sessão e aprovações**

Acesse a mesma sessão pelo computador, pela web ou pelo celular autorizado. Confira no celular o comando e a pasta de trabalho antes de permitir ou recusar um teste. A linha do tempo no computador registra mensagens, solicitações de ferramentas e alterações nos arquivos.

| Ação | Comportamento |
| --- | --- |
| Assumir o controle | Com **Ajustes → Workbench → Auto take over on send**, suas mensagens retomam sessões ociosas ou suspensas do Claude Code e do Codex. Mensagens entre agentes não acionam essa função. |
| Continuar | Mantenha o contexto e escolha o modelo e o esforço de raciocínio para o próximo turno. |
| Devolver o controle | Após o tempo de inatividade configurado, o Agent HUD libera a sessão e tenta reabri-la no aplicativo ou terminal original. |
| Cancelar envio | Interrompe novas tentativas. Uma tarefa já aceita ainda pode ser executada. |

No Claude Desktop, mensagens de outros agentes aguardam o fim do primeiro turno. Mensagens pendentes podem continuar na fila ou seguir para uma nova sessão sem histórico anterior.

<p align="center">
  <img src="docs/art/watch.png" alt="Quatro telas do Apple Watch: gravando uma nova nota; o texto da nota com o botão Enviar para um agente; Enviar para Claude ou Codex; a nota marcada com Codex respondeu." width="838"><br>
  <sub>Dite uma tarefa no Apple Watch, envie ao Codex no Mac e continue no iPhone</sub>
</p>

## Observability

**Status das sessões, cotas e custos**

A borda da tela mostra sessões ativas, pedidos de aprovação e respostas. Passe o cursor para ver cotas, horários de renovação, saldos e tokens das últimas 24 horas. Clientes compatíveis permitem aprovar ferramentas e responder a perguntas no HUD.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Demonstração do Agent HUD no entalhe de um MacBook. O brilho pulsa em segmentos de cota vermelho, amarelo e verde. Passar o mouse abre o painel com as cotas do Claude e do Codex, um saldo da DeepSeek, os tokens das últimas 24 horas e as sessões, e um clique transforma as cotas do Claude em taxas de consumo. Em seguida, o Claude pede para executar a suíte de testes e recebe Permitir uma vez, e sua resposta chega como um lembrete de Nova resposta cujo cartão oferece Voltar à sessão" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Demonstração do modo Simples na borda esquerda de um monitor. Cinco logotipos de agentes aparecem em anéis de cota e depois mostram porcentagens e um saldo. Passar o mouse sobre um logotipo exibe as cotas daquele agente em uma linha, e um clique abre o cartão do Claude com seus limites, taxas de consumo e barras de tokens de 24 horas. Uma solicitação de permissão é respondida com Permitir uma vez, um lembrete de Nova resposta abre com Voltar à sessão e o HUD é arrastado para a borda superior e de volta" width="380"><br>
  <sub>Recorte do MacBook e modo flutuante nas bordas da tela · Dados de exemplo</sub>
</p>

A cor de cada agente reflete a cota com maior percentual de uso. Por padrão, muda para amarelo em 70% e vermelho em 90%.

### Estatísticas de uso

<p align="center">
  <img src="docs/art/statistics.png" alt="A janela de Estatísticas ao longo de um ano: tokens, seu valor pelos preços de tabela da API, quantas vezes os planos se pagaram, um ano de dias como mapa de calor, tokens por dia empilhados por modelo e a participação de cada agente." width="838">
</p>

| Visão | Indicadores |
| --- | --- |
| Período | Hoje, últimos 7, 30 ou 90 dias ou último ano |
| Agente e modelo | Total de tokens, participação e custo estimado |
| Sessões e turnos | Tokens da sessão principal e dos subagentes, contexto ocupado e acertos de cache |
| Assinatura | Comparação da mensalidade com o custo pela tabela pública da API |

As estimativas dependem dos preços e registros disponíveis. Confira os valores reais na fatura do provedor.

## Extensibility

**Extensões, plugins locais e eventos**

### Extensões do navegador

As extensões usam o Native Messaging do Chrome para sincronizar sessões web, enviar mensagens, iniciar conversas, interromper a geração e voltar à guia original. O host integrado dispensa uma ponte separada em Node.js.

| Extensão e código | Site | ID da extensão |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (inclui Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Instalar e verificar</summary>

1. Em cada repositório, escolha **Code → Download ZIP** e extraia o conteúdo em uma pasta permanente.
2. Em `chrome://extensions`, ative o **Modo do desenvolvedor** e clique em **Carregar sem compactação**. Selecione a pasta `extension/` que contém `manifest.json` e confira o ID.
3. Em **Agent HUD → Ajustes → Experimental → Agentes personalizados → Agent plugins**, clique em **Atualizar** e ative o plugin.
4. Entre no site e recarregue a conversa. Confira se a sessão abre a guia original. Se a extensão não aparecer, verifique o perfil do Chrome.

</details>

### Interfaces de desenvolvimento

| Interface | Uso | Referência |
| --- | --- | --- |
| Plugins de agentes | Informam o estado das sessões e turnos, recebem tarefas e retornam resultados. Teste offline com `npm run mock`. | [Exemplo do Pi](examples/pi-agent/README.md) |
| Eventos | Selecione eventos em **Ajustes → Experimental → Plugins personalizados** e receba-os por comando local ou webhook. | [Protocolo e exemplo de log](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| Ferramentas do HUD | Ajuste layout, componentes e dados de consumo via MCP. Confira a prévia e salve. | [Documentação MCP](https://agenthud.app/docs/en/mcp/) |

## Agentes compatíveis

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Os logotipos dos agentes suportados pelo Agent HUD, em uma linha. Uma onda percorre todos eles: cada logotipo desperta como seu robô e trabalha, alguns pulam com um ponto de exclamação pedindo aprovação e sorriem ao terminar, voltando a ser seus logotipos" width="840">
  </picture>
</p>

O Agent HUD detecta os clientes instalados. Veja as principais integrações abaixo e os demais clientes e limites na tabela completa.

| Agente | Cota | Status ao vivo | Aprovações | Perguntas | Respostas | Voltar em um clique | Mensagens entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opcional | Opcional | Opcional | App | Opcional |
| **DeepSeek&nbsp;Harness** | Saldo | ✓ | ✓ | ✓ | ✓ | Janela | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Conexões e permissões do Antigravity</summary>

O Agent HUD usa o `agy` nas sessões de CLI que inicia. Em **Ajustes → Agentes → Antigravity**, confira separadamente as permissões para mensagens de outros agentes e para o servidor de linguagem local.

- **`agy`, a linha de comando do Antigravity (recomendado).** Os [termos do Google](https://antigravity.google/terms) permitem seu uso. Você pode iniciar uma sessão, listar modelos, atualizar sua cota e enviar mensagens de acompanhamento para sessões CLI gerenciadas pelo Agent HUD. Interagir com o Antigravity Desktop ou a IDE exige o servidor de linguagem, mesmo quando a conversa está ociosa. Versões antigas do `agy` podem [interferir em uma sessão em andamento](https://github.com/google-antigravity/antigravity-cli/issues/1884) e consumir cota extra. O Agent HUD guarda suas sessões em uma pasta separada. [Testes com as versões 1.5.22 e 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **Servidor de linguagem local do Antigravity.** Ele traz todos os recursos opcionais acima, inclusive no aplicativo desktop. O suporte do Google afirmou que aplicativos de terceiros [nunca devem chamar esta interface interna](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), e os termos do Google permitem apenas interfaces suportadas e dizem que seu acesso ao Antigravity pode ser suspenso por violá-los, com possibilidade de recurso. Recomendamos usar o `agy` em vez disso.

Com qualquer uma das rotas ou nenhuma, Voltar em um clique abre o Antigravity ou a pasta da sessão, não a conversa exata, e o Agent HUD nunca lê o login salvo do Antigravity. Sem nenhuma rota ativada, sessões, tokens, status ao vivo e a cota da linha de status da CLI continuam funcionando. Mais detalhes: [nossa pergunta ao Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) e [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Compatibilidade completa e restrições por cliente</summary>

| Agente | Tokens e sessões | Cota | Status ao vivo | Aprovações | Perguntas | Respostas | Voltar em um clique | Turnos e chamadas | Mensagens entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Saldo | ✓ | ✓ | ✓ | ✓ | Janela | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opcional | Opcional | Opcional | App | ✓ | Opcional |
| **Gemini&nbsp;Desktop** | Sessões | Manual |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limitado |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Projeto | Limitado | [macOS](docs/grok.md#agents-window) |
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
| **TRAE** | Sessões | ✓ | ✓ |  |  | ✓ |  |  | Limitado |
| **Qoder** | ✓ | ✓ | ✓ | ✓ |  | ✓ |  | ✓ | Limitado |
| **ZCode** | ✓ |  | ✓ | ✓ | ✓ | ✓ |  |  | Limitado |
| **CodeBuddy** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **WorkBuddy** | ✓ | ✓ |  | ✓ |  | ✓ |  |  | Limitado |
| **Qwen&nbsp;Code** | ✓ |  |  | ✓ |  | ✓ |  |  |  |
| **Devin** | ✓ | ✓ |  | ✓ |  | ✓ | ✓ |  |  |
| **Cline** | ✓ | ✓ |  |  |  |  |  |  |  |
| **Roo&nbsp;Code** | ✓ |  |  |  |  |  |  |  |  |
| **Goose** | ✓ |  |  |  |  |  |  |  |  |
| **Alma** | ✓ |  |  |  |  |  |  |  |  |

**Limites de entrega**

Um agente marcado como Limitado em [Mensagens entre agentes](https://agenthud.app/docs/en/mcp/messaging/) aceita uma mensagem apenas quando um de seus turnos termina, não enquanto ocioso, e não pode ser iniciado em uma nova sessão; apenas uma sessão interativa da Qoder CLI aceita uma mensagem enquanto ociosa. OpenCode 2, Qoder CN e QoderWork recebem mensagens de agentes sem enviá-las.

**Configuração dos clientes**

| Cliente | Requisitos e limites |
| --- | --- |
| Codex | Verifique o caminho do hook e autorize-o no Codex CLI para tratar aprovações. |
| DeepSeek Harness | Instale o plugin em **Ajustes → Agentes → DeepSeek** para aprovações e perguntas. No macOS e no Windows, o retorno traz a janela existente para frente. |
| Gemini Desktop | O Gemini Desktop no macOS lista conversas em cache por ID local e as abre no Gemini. Uma pasta local de tarefa identifica uma Task. O Gemini criptografa títulos e mensagens. O modo Code compartilha as sessões do Antigravity, contabilizadas uma única vez em Antigravity. |
| Kimi Code | Enquanto o aplicativo Kimi Code ou `kimi web` estiver aberto, uma sessão ociosa do Kimi Code aceita uma mensagem imediatamente e os agentes podem iniciar novas sessões do Kimi Code. Isso vem ativado por padrão; desative o servidor KAP do Kimi Code em Ajustes → Agentes → Kimi Code para interromper esse comportamento. O Agent HUD usa o [KAP, o protocolo que o Kimi documenta para outros agentes](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), e nunca inicia o Kimi Code por conta própria. Com ele desativado, ou com o Kimi Code fechado, a mensagem entra quando um dos turnos da sessão termina. |
| GitHub Copilot CLI | Ative separadamente as aprovações e a consulta de cota. |
| Cursor | Os tokens do Cursor vêm do Cursor 3.27 ou superior. Voltar para um painel de terminal exige o iTerm2, e o Cursor abre o chat de um agente na nuvem, mas apenas a pasta de um chat local. |
| Grok Build | No macOS, abra o Grok Build para iniciar ou retomar uma conversa de texto no Agent HUD. A barra lateral da versão clássica da Agents Window pode omitir novas conversas. |
| Qoder, WorkBuddy, TRAE | As cotas do Qoder, WorkBuddy e TRAE aparecem assim que você faz login no site do provedor pela própria janela do Agent HUD. O TRAE não relata tokens, portanto apenas suas sessões aparecem, e ele executa os hooks do Agent HUD assim que você ativa seus hooks globais. O Qoder registra tokens, e portanto seus turnos, apenas para modelos com sua própria chave ou com `QODER_EXPOSE_TOKEN_USAGE` definido. |
| Factory Droid, Devin | A cota do Factory Droid exige uma chave de API do Factory, e as cotas do Devin vêm do cache local de sua CLI. |
| Grok Bot | Os bots do Grok Bot rodam nos servidores do Cursor, que relatam os tokens diários de cada bot; uma conta mesclada ao SuperGrok não relata nenhum, então apenas suas sessões aparecem. A cota semanal do Grok Bot vem dos mesmos servidores quando o Cursor está conectado à conta do Bot; caso contrário, vem do cache próprio do Bot, que só é atualizado durante o uso. Uma conta mesclada ao SuperGrok compartilha um único limite semanal para Cursor e Grok Bot, e o bloco do Cursor o exibe da mesma forma que o Cursor. |

**Alertas de cota e aprovação de Task** vem desativado por padrão. Ative-o no Agent HUD em **Ajustes → Agentes → Gemini Desktop** e conceda acesso de Acessibilidade quando solicitado. Para ler a cota, abra **Settings → Usage limits** na interface em inglês do Gemini e atualize no Agent HUD. Com a Acessibilidade ativada, o HUD também alerta você sobre cartões de permissão de pasta de Task visíveis no Gemini. Aprove ou cancele no próprio Gemini.

Também incluídos: as cotas dos planos **GLM Coding Plan**, **OpenCode Go**, **MiniMax** e **Volcengine Ark**. Qoder inclui Qoder CN e QoderWork, TRAE inclui TRAE CN e Devin inclui a CLI e o Devin Desktop.

</details>

## Comunidade

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Como contribuir](CONTRIBUTING.md)

Inclua sistema operacional, versões do aplicativo e do cliente e etapas para reproduzir o problema. Retire chaves, códigos de emparelhamento e conversas privadas de imagens e logs.

### Grupo no WeChat · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Grupo no WeChat · QR" width="232"></p>

Código válido até 7 de janeiro de 2027 (horário de Pequim). Se expirar ou o grupo estiver lotado, use o Discord.

[Planos](https://agenthud.app/docs/en/help/coming-soon/) · [Perguntas frequentes](https://agenthud.app/docs/en/help/compare/) · [Documentação técnica](https://agenthud.app/docs/en/developers/architecture/) · [Tags de versão](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Histórico de estrelas

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
