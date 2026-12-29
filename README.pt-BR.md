<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>Uma única bancada para seus agentes de IA.</strong><br>
  Na sua tela. No seu celular. No seu pulso.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Baixar Agent HUD para Mac" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone e Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Compilar Agent HUD a partir do código-fonte" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Site</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#comunidade">Grupo no WeChat</a> · <a href="#agentes-suportados">Agentes suportados</a> · <a href="docs/README.md">Documentação</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <strong>Português (Brasil)</strong> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="Página do Agent HUD em uma janela de navegador no endereço do próprio computador. À esquerda, as sessões do computador agrupadas por projeto, cada uma com o logotipo do seu agente, uma sessão iniciada a partir de outra listada logo abaixo dela e duas marcadas com 1 aguardando. No centro, uma conversa do Claude Code com uma solicitação para executar os testes de checkout e seus botões Recusar e Permitir e, abaixo da caixa de resposta, as opções de modelo, raciocínio e permissão. À direita, a aba Linha do tempo: os turnos da sessão em uma única linha e suas mensagens com outros agentes ramificando-se a partir dela, com um +2 onde mais ramificações estão recolhidas juntas. No canto inferior esquerdo, a cota ou o saldo de cada agente." width="838"><br>
  <sub>As sessões de todos os agentes em uma só página, servida pelo seu próprio computador · Dados de exemplo</sub>
</p>

Seus agentes trabalham no seu computador. O Agent HUD reúne todos em um só lugar: veja quem está trabalhando e quem está aguardando, retome uma conversa e tome a próxima decisão. Na sua mesa, e depois que você sai dela.

## Instalar

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, com Homebrew
npx @agenthud/install                            # Mac, Windows ou Linux, com Node.js
```

Ou baixe a [versão compilada](https://agenthud.app/mac). Se o Agent HUD for útil para você, uma estrela ajuda outras pessoas a encontrá-lo.

## Uma única bancada, em qualquer navegador.

**Todas as sessões, em um só lugar.** A [versão compilada](https://agenthud.app/mac) serve a página acima diretamente do seu computador. Abra-a neste computador ou em um celular, tablet ou outro computador na mesma rede.

- **Veja quem está aguardando**: todas as sessões, agrupadas por projeto, com o ícone do respectivo agente.
- **Aprove ali mesmo**: permita ou recuse uma chamada de ferramenta, responda a uma pergunta, envie uma resposta ou inicie uma nova sessão.
- **Acompanhe o trabalho**: o plano conforme ele avança e o que o agente alterou em cada arquivo.

## Na sua tela.

**Seus agentes, num relance.** A borda da sua tela mostra quem ainda está ocupado, quem já terminou e quem está esperando por você.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Demonstração do Agent HUD no entalhe de um MacBook. O brilho pulsa em segmentos de cota vermelho, amarelo e verde. Passar o mouse abre o painel com as cotas do Claude e do Codex, um saldo da DeepSeek, os tokens das últimas 24 horas e as sessões, e um clique transforma as cotas do Claude em taxas de consumo. Em seguida, o Claude pede para executar a suíte de testes e recebe Permitir uma vez, e sua resposta chega como um lembrete de Nova resposta cujo cartão oferece Voltar à sessão" width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Demonstração do modo Simples na borda esquerda de um monitor. Cinco logotipos de agentes aparecem em anéis de cota e depois mostram porcentagens e um saldo. Passar o mouse sobre um logotipo exibe as cotas daquele agente em uma linha, e um clique abre o cartão do Claude com seus limites, taxas de consumo e barras de tokens de 24 horas. Uma solicitação de permissão é respondida com Permitir uma vez, um lembrete de Nova resposta abre com Voltar à sessão e o HUD é arrastado para a borda superior e de volta" width="380"><br>
  <sub>Modo Entalhe no entalhe do MacBook · Modo Simples em qualquer borda da tela · Dados de exemplo</sub>
</p>

- **Brilho**: uma cor por agente, baseada na sua cota mais utilizada. Verde, amarelo a partir de 70% usado, vermelho a partir de 90%.
- **Passar o mouse**: cotas com seus horários de redefinição, saldos, os tokens das últimas 24 horas e as sessões.
- **Solicitações**: aprove, recuse ou responda diretamente no HUD e volte para a sessão com um clique.

## No seu celular.

**Continue avançando quando decisões forem necessárias.** No iPhone, acompanhe o progresso, leia respostas e continue a conversa. Quando um agente chegar a algo que só você pode decidir, responda por lá.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD no iPhone. Início: limite semanal do Claude e uma solicitação aguardando aprovação. Sessões: tokens de hoje e sessões por projeto, com uma sessão iniciada a partir de outra listada logo abaixo dela. A página de uma sessão com suas abas Conversa, Linha do tempo, Tarefas e Alterações e a solicitação na conversa." width="838">
</p>

## No seu pulso.

**Comece pelo pulso, continue no iPhone.** Levante o pulso e fale uma ideia, e ela vira uma sessão no Mac em casa. A resposta volta para o seu relógio.

<p align="center">
  <img src="docs/art/watch.png" alt="Quatro telas do Apple Watch: gravando uma nova nota; o texto da nota com o botão Enviar para um agente; Enviar para Claude ou Codex; a nota marcada com Codex respondeu." width="838"><br>
  <sub>Uma nota falada no Apple Watch vira uma sessão do Codex no Mac · Celular e relógio fora de casa precisam do <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## Deixe seus agentes conversarem entre si.

**Continue uma conversa.** Quando o Agent HUD gerencia uma sessão compatível do Claude Code ou do Codex, você pode escolher o modelo e o esforço de raciocínio para o próximo turno. **Devolver** tenta reabrir o cliente original. Se o Claude Desktop estiver aguardando sua primeira mensagem, as mensagens de agentes na fila seguem após esse primeiro turno.

**Mensagens esperando por você.** Coloque uma mensagem na fila para a sessão original, visualize a conversa ou envie-a para uma nova sessão sem o histórico anterior. **Cancelar envio** interrompe novas tentativas de entrega pelo Agent HUD. Uma mensagem já aceita pelo cliente ainda pode ser executada.

**Seus agentes também usam o Agent HUD.** Por meio de seu servidor MCP integrado, o Claude Code pode pedir a uma sessão do Codex para revisar uma alteração e receber a resposta de volta, ou iniciar uma nova sessão e transferir a tarefa.

- **Uma mensagem, não a conversa inteira**: apenas o que o agente escreve é enviado. O próprio projeto é o contexto compartilhado.
- **Monte sua própria interface**: diga a um agente como você quer que o HUD fique, veja a prévia e mantenha a mudança com **Salvar**.

[Agentes trocando mensagens entre si](https://agenthud.app/docs/en/mcp/messaging/)

## Agentes suportados

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Os logotipos dos agentes suportados pelo Agent HUD, em uma linha. Uma onda percorre todos eles: cada logotipo desperta como seu robô e trabalha, alguns pulam com um ponto de exclamação pedindo aprovação e sorriem ao terminar, voltando a ser seus logotipos" width="840">
  </picture>
</p>

Instale e faça login nos agentes que você quer acompanhar; o Agent HUD os encontra sozinho. Estes quatro fazem tudo:

| Agente | Cota | Status ao vivo | Aprovações | Perguntas | Respostas | Voltar em um clique | Mensagens entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opcional | Opcional | Opcional | App | Opcional |
| **DeepSeek&nbsp;Harness** | Saldo | ✓ | ✓ | ✓ | ✓ | Janela | ✓ |

**Problema conhecido: Antigravity.** Os recursos opcionais acima vêm desativados por padrão. O Agent HUD pode trabalhar com o Antigravity de duas formas. Você ativa uma manualmente em Ajustes → Agentes → Antigravity → Rota, depois de ler os riscos envolvidos, e a escolha é sua.

- **`agy`, a linha de comando do Antigravity (recomendado).** Os [termos do Google](https://antigravity.google/terms) permitem seu uso. Você pode iniciar uma sessão, listar modelos, atualizar sua cota e enviar mensagens de acompanhamento para sessões CLI gerenciadas pelo Agent HUD. Interagir com o Antigravity Desktop ou a IDE exige o servidor de linguagem, mesmo quando a conversa está ociosa. O `agy` tem um bug conhecido: desde a versão 1.5.17, um `agy` recém-iniciado pode assumir uma conversa que outro `agy` está executando ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), o que pode atrapalhar seu trabalho e consumir cota, às vezes bastante. Reproduzimos isso nas versões 1.5.18 e 1.5.21 e não encontramos forma de evitar externamente, por isso recomendamos usar esta rota apenas quando nenhuma outra sessão CLI do Antigravity estiver em execução.
- **Servidor de linguagem local do Antigravity.** Ele traz todos os recursos opcionais acima, inclusive no aplicativo desktop. O suporte do Google afirmou que aplicativos de terceiros [nunca devem chamar esta interface interna](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), e os termos do Google permitem apenas interfaces suportadas e dizem que seu acesso ao Antigravity pode ser suspenso por violá-los, com possibilidade de recurso. Recomendamos usar o `agy` em vez disso.

Com qualquer uma das rotas ou nenhuma, Voltar em um clique abre o Antigravity ou a pasta da sessão, não a conversa exata, e o Agent HUD nunca lê o login salvo do Antigravity. Sem nenhuma rota ativada, sessões, tokens, status ao vivo e a cota da linha de status da CLI continuam funcionando; no Windows, onde a linha de status não pode ser instalada, a cota precisa de uma das rotas. Mais detalhes: [nossa pergunta ao Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) e [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>Os outros 25 agentes, e o que funciona com cada um</strong></summary>

| Agente | Tokens e sessões | Cota | Status ao vivo | Aprovações | Perguntas | Respostas | Voltar em um clique | Turnos e chamadas | Mensagens entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Saldo | ✓ | ✓ | ✓ | ✓ | Janela | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opcional | Opcional | Opcional | App | ✓ | Opcional |
| **Gemini&nbsp;Desktop** | Sessões | Manual |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limitado |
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

O Gemini Desktop no macOS lista conversas em cache por ID local e as abre no Gemini. Uma pasta local de tarefa identifica uma Task. O Gemini criptografa títulos e mensagens. **Alertas de cota e aprovação de Task** vem desativado por padrão. Ative-o no Agent HUD em **Ajustes → Agentes → Gemini Desktop** e conceda acesso de Acessibilidade quando solicitado. Para ler a cota, abra **Settings → Usage limits** na interface em inglês do Gemini e atualize no Agent HUD. O modo Code compartilha as sessões do Antigravity, contabilizadas uma única vez em Antigravity. Com a Acessibilidade ativada, o HUD também alerta você sobre cartões de permissão de pasta de Task visíveis no Gemini. Aprove ou cancele no próprio Gemini.

Mensagens marcadas como **Limitado** significam que a mensagem só entra quando um dos turnos da sessão termina: uma sessão ociosa não a recebe até você iniciar outro turno nela.

**Kimi**: enquanto o aplicativo Kimi Code ou `kimi web` estiver aberto, uma sessão ociosa do Kimi Code aceita uma mensagem imediatamente e os agentes podem iniciar novas sessões do Kimi Code. Isso vem ativado por padrão; desative o servidor KAP do Kimi Code em Ajustes → Agentes → Kimi Code para interromper esse comportamento. O Agent HUD usa o [KAP, o protocolo que o Kimi documenta para outros agentes](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), e nunca inicia o Kimi Code por conta própria. Com ele desativado, ou com o Kimi Code fechado, a mensagem entra quando um dos turnos da sessão termina.

Também incluídos: as cotas dos planos **GLM Coding Plan**, **OpenCode Go**, **MiniMax** e **Volcengine Ark**. Qoder inclui Qoder CN e QoderWork, TRAE inclui TRAE CN e Devin inclui a CLI e o Devin Desktop. As aprovações da Codex CLI exigem que seu hook seja marcado como confiável no Codex (as do aplicativo Codex não exigem nada), as aprovações e perguntas do DeepSeek Harness exigem o plugin do Agent HUD (Ajustes → Agentes → DeepSeek), e as aprovações e a cota do Copilot são ativadas individualmente em Ajustes. As cotas do Qoder, WorkBuddy e TRAE aparecem assim que você faz login no site do provedor pela própria janela do Agent HUD. O TRAE não relata tokens, portanto apenas suas sessões aparecem, e ele executa os hooks do Agent HUD assim que você ativa seus hooks globais. O Qoder registra tokens, e portanto seus turnos, apenas para modelos com sua própria chave ou com `QODER_EXPOSE_TOKEN_USAGE` definido. Voltar para um painel de terminal exige o iTerm2, e o Cursor abre o chat de um agente na nuvem, mas apenas a pasta de um chat local. O Voltar em um clique do DeepSeek Harness traz a janela do aplicativo desktop para a frente no macOS e no Windows, não a sessão em si; no Windows o link já nomeia a sessão, para quando o Harness passar a suportá-lo. Um agente marcado como Limitado em [Mensagens entre agentes](https://agenthud.app/docs/en/mcp/messaging/) aceita uma mensagem apenas quando um de seus turnos termina, não enquanto ocioso, e não pode ser iniciado em uma nova sessão; apenas uma sessão interativa da Qoder CLI aceita uma mensagem enquanto ociosa. OpenCode 2, Qoder CN e QoderWork recebem mensagens de agentes sem enviá-las. A cota do Factory Droid exige uma chave de API do Factory, e as cotas do Devin vêm do cache local de sua CLI. Os tokens do Cursor vêm do Cursor 3.27 ou superior. Os bots do Grok Bot rodam nos servidores do Cursor, que relatam os tokens diários de cada bot; uma conta mesclada ao SuperGrok não relata nenhum, então apenas suas sessões aparecem. A cota semanal do Grok Bot vem dos mesmos servidores quando o Cursor está conectado à conta do Bot; caso contrário, vem do cache próprio do Bot, que só é atualizado durante o uso. Uma conta mesclada ao SuperGrok compartilha um único limite semanal para Cursor e Grok Bot, e o bloco do Cursor o exibe da mesma forma que o Cursor.

</details>

## Conheça seu uso de tokens.

**As cotas mostram quanto resta. O uso de tokens mostra como foi gasto**: quais agentes, modelos e sessões, e como isso mudou ao longo do tempo.

<p align="center">
  <img src="docs/art/statistics.png" alt="A janela de Estatísticas ao longo de um ano: tokens, seu valor pelos preços de tabela da API, quantas vezes os planos se pagaram, um ano de dias como mapa de calor, tokens por dia empilhados por modelo e a participação de cada agente." width="838">
</p>

| Dimensão | O que você pode acompanhar |
| --- | --- |
| **Tempo** | Hoje, os últimos 7, 30 ou 90 dias, ou um ano. Todos os tokens permanecem no seu computador. |
| **Agentes&nbsp;e&nbsp;modelos** | A participação, os tokens e o custo de cada agente, além dos modelos por trás deles. |
| **Sessões&nbsp;e&nbsp;turnos** | Os tokens de uma sessão junto com a parcela de seus subagentes, preenchimento de contexto e acertos de cache. |
| **Custo&nbsp;e&nbsp;planos** | Uma estimativa a preço de tabela e quanto o uso de cada plano custaria pelos preços de API. |

## Consumo reduzido.

**Um HUD roda o dia inteiro, então permanecer leve faz parte da experiência.** Medido em um Mac real em repouso, não apenas estimado:

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>cerca de 7%</h3>de um núcleo de CPU</td>
    <td align="center" width="33%"><h3>cerca de 240 MB</h3>de memória</td>
    <td align="center" width="33%"><h3>cerca de 0,1 Wh</h3>em um dia de 8 horas</td>
  </tr>
</table>

Construído com Tauri 2: um núcleo em Rust, uma interface em React e uma fina camada nativa para cada sistema. macOS e Windows hoje; Linux em prévia. [Como é medido](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Seus agentes, onde quer que você esteja.** Na mesma rede, tudo marcado com ✓ é gratuito. O Remote leva tudo isso para qualquer rede através do seu próprio iCloud e adiciona o que está marcado com ★.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Cotas, saldos, estatísticas de tokens e sessões | ✓ | ✓ |
| Conversas e mensagens para seus agentes | ★ | ★ |
| Chamadas de ferramentas, perguntas e planos | ★ | ★ |
| Uma nota falada que vira uma nova sessão | ★ | ★ |
| Alertas e Atividades ao Vivo | ★ | ★ |

<sub>✓ Gratuito · ★ Requer assinatura</sub>

**Assine na App Store**, dentro do aplicativo para iPhone: [China continental](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [Internacional](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Mantenha seus dados seguros.

- **Lido no seu computador**: os registros que seus agentes já mantêm. O histórico de uso fica em um banco de dados local.
- **Lido de cada provedor**: cotas e saldos, usando o login já existente do agente. Nenhuma leitura envia mensagem para um modelo.
- **Enviado para fora**: nada, em uma compilação a partir deste código-fonte.

O que a versão compilada envia para seu iPhone e Apple Watch, e como é criptografado: [seus dados](docs/data.md).

## Comunidade

Dúvidas, ideias e relatos de bugs são bem-vindos no [Discord](https://discord.gg/cpTPDgWwXR), no [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), no grupo do WeChat ou nas [issues](https://github.com/jazzenchen/agent-hud-open/issues).

Escaneie com o WeChat para entrar em **Agent Hud 交流 02**.

<p><img src="docs/art/wechat-group.png" alt="Código QR para o grupo do WeChat Agent Hud 交流 02" width="220"></p>

Válido até 31 de dezembro de 2026 (horário da China). Se o código expirar ou o grupo estiver cheio, fale comigo no Discord.

## Mais

[Em breve](docs/roadmap.md) · [Perguntas frequentes](docs/common-questions.md) · [Compilar a partir do código-fonte](docs/build-from-source.md) · [Documentação](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [Grupo no WeChat](#comunidade) · [Apache-2.0](LICENSE)

## Histórico de estrelas

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Gráfico do histórico de estrelas" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
