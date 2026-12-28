<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>Un solo espacio de trabajo para tus agentes de IA.</strong><br>
  En tu pantalla. En tu teléfono. En tu muñeca.
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Descargar Agent HUD para Mac" width="180" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone y Apple Watch" width="138" height="36"></a>
  <a href="docs/build-from-source.md"><img src="docs/buttons/source.svg" alt="Compilar Agent HUD desde el código fuente" width="181" height="36"></a>
</p>

<p align="center">
  <a href="https://agenthud.app">Sitio web</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#comunidad">Grupo de WeChat</a> · <a href="#agentes-compatibles">Agentes compatibles</a> · <a href="docs/README.md">Documentación</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <strong>Español</strong> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="jazzenchen/agent-hud-open | Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="La página de Agent HUD en una ventana del navegador servida desde la propia dirección de este equipo. A la izquierda, las sesiones del equipo agrupadas por proyecto, cada una con el logotipo de su agente, una sesión iniciada desde otra listada debajo y dos marcadas con «1 waiting». En el centro, una conversación de Claude Code con una solicitud para ejecutar las pruebas de checkout y sus botones «Deny» y «Allow», y debajo del cuadro de respuesta las opciones de modelo, pensamiento y permisos. A la derecha, la pestaña «Timeline»: los turnos de la sesión en una línea y sus mensajes con otros agentes ramificándose desde ella, con un «+2» donde se agrupan más ramas. Abajo a la izquierda, la cuota o el saldo de cada agente." width="838"><br>
  <sub>Las sesiones de todos tus agentes en una sola página, servida por tu propio equipo · Datos de muestra</sub>
</p>

Tus agentes trabajan en tu equipo. Agent HUD los reúne en un solo lugar: consulta quién está trabajando y quién espera tu respuesta, retoma una conversación y toma la siguiente decisión. En tu escritorio y también cuando te alejas de él.

## Instalación

```sh
brew install --cask jazzenchen/tap/agent-hud     # Mac, con Homebrew
npx @agenthud/install                            # Mac, Windows o Linux, con Node.js
```

O descarga la [versión compilada](https://agenthud.app/mac). Si Agent HUD te resulta útil, una estrella ayuda a que más personas lo descubran.

## Un solo espacio de trabajo, en cualquier navegador.

**Todas las sesiones en un solo lugar.** La [versión compilada](https://agenthud.app/mac) sirve la página anterior desde tu propio equipo. Ábrela en ese mismo equipo o desde un teléfono, una tableta u otro ordenador en la misma red.

- **Ve quién está esperando**: todas las sesiones, agrupadas por proyecto y con el icono de su agente.
- **Aprueba ahí mismo**: permite o rechaza una llamada a herramienta, responde a una pregunta, contesta o inicia una nueva sesión.
- **Sigue el trabajo**: el plan a medida que avanza y los cambios que el agente ha hecho en cada archivo.

## En tu pantalla.

**Tus agentes, de un vistazo.** El borde de tu pantalla te indica quién sigue ocupado, quién ha terminado y quién te está esperando.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Recorrido por Agent HUD en el notch de un MacBook. El resplandor respira en segmentos de cuota rojos, amarillos y verdes. Al pasar el cursor se abre el panel con las cuotas de Claude y Codex, un saldo de DeepSeek, los tokens de las últimas 24 horas y las sesiones; un clic cambia las cuotas de Claude a tasas de consumo. Después, Claude pide permiso para ejecutar la suite de pruebas y se responde con «Allow once»; su respuesta llega como un aviso «New reply» cuya tarjeta ofrece «Return to session»." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Recorrido por el modo Simple en el borde izquierdo de una pantalla. Cinco logotipos de agentes aparecen dentro de anillos de cuota y luego muestran porcentajes y un saldo. Al pasar el cursor sobre un logotipo se muestran sus cuotas en una línea, y un clic abre la tarjeta de Claude con sus límites, tasas de consumo y las barras de tokens de 24 horas. Una solicitud de permiso se responde con «Allow once», aparece un aviso «New reply» con «Return to session» y el HUD se arrastra al borde superior y de vuelta." width="380"><br>
  <sub>Modo Notch en el notch de un MacBook · Modo Simple en cualquier borde de la pantalla · Datos de muestra</sub>
</p>

- **Resplandor**: un color por agente según su cuota más utilizada. Verde, amarillo a partir del 70 % de uso y rojo a partir del 90 %.
- **Al pasar el cursor**: cuotas con sus reinicios, saldos, los tokens de las últimas 24 horas y las sesiones.
- **Solicitudes**: aprueba, rechaza o responde directamente desde el HUD y vuelve a la sesión con un solo clic.

## En tu teléfono.

**Sigue avanzando cuando haga falta tomar decisiones.** En el iPhone, revisa el progreso, lee respuestas y continúa la conversación. Cuando un agente llega a un punto que solo tú puedes decidir, respóndele desde ahí.

<p align="center">
  <img src="docs/art/phone.png" alt="Agent HUD en iPhone. Inicio: el límite semanal de Claude y una solicitud pendiente de aprobación. Sesiones: los tokens de hoy y las sesiones agrupadas por proyecto, con una sesión iniciada desde otra listada debajo. Página de una sesión con sus pestañas «Conversation», «Timeline», «Tasks» y «Changes» y la solicitud dentro de la conversación." width="838">
</p>

## En tu muñeca.

**Empieza desde tu muñeca, continúa en tu iPhone.** Levanta la muñeca y dicta una idea: se convertirá en una sesión en el Mac de tu casa. La respuesta vuelve directamente a tu reloj.

<p align="center">
  <img src="docs/art/watch.png" alt="Cuatro pantallas del Apple Watch: grabando una nueva nota; el texto de la nota con el botón «Send to an agent»; elegir «Send to Claude» o «Codex»; la nota marcada con que Codex ha respondido." width="838"><br>
  <sub>Una nota dictada al Apple Watch se convierte en una sesión de Codex en el Mac · Usar el teléfono y el reloj fuera de casa requiere <a href="#agent-hud-remote">Agent HUD Remote</a></sub>
</p>

## Deja que tus agentes hablen entre sí.

**Continúa una conversación.** Cuando Agent HUD gestiona una sesión compatible de Claude Code o Codex, puedes elegir el modelo y el esfuerzo de razonamiento para el siguiente turno. **Hand back** intenta volver a abrir el cliente original. Si Claude Desktop está esperando tu primer mensaje, los mensajes en cola de otros agentes se envían después de ese primer turno.

**Mensajes esperándote.** Pon un mensaje en cola para la sesión original, consulta la conversación o envíalo a una sesión nueva sin su historial. **Cancel sending** detiene nuevos intentos de entrega por parte de Agent HUD. Un mensaje que el cliente ya haya aceptado puede seguir ejecutándose.

**Tus agentes también usan Agent HUD.** A través de su servidor MCP integrado, Claude Code puede pedirle a una sesión de Codex que revise un cambio y recibir la respuesta, o iniciar una sesión nueva y delegarle la tarea.

- **Un mensaje, no toda la conversación**: solo se transmite lo que escribe el agente. El propio proyecto es el contexto compartido.
- **Crea tu propia interfaz**: dile a un agente cómo quieres que se vea el HUD, revisa la vista previa y guárdala con **Save**.

[Cómo se envían mensajes los agentes entre sí](https://agenthud.app/docs/en/mcp/messaging/)

## Agentes compatibles

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Los logotipos de los agentes compatibles con Agent HUD en una fila. Una ola recorre la fila: cada logotipo cobra vida en forma de bot y se pone a trabajar, algunos saltan con un signo de exclamación para pedir aprobación y al terminar sonríen y vuelven a ser sus logotipos." width="840">
  </picture>
</p>

Instala e inicia sesión en los agentes que quieras seguir; Agent HUD los detecta automáticamente. Estos cuatro ofrecen todas las funciones:

| Agente | Cuota | Estado en vivo | Aprobaciones | Preguntas | Respuestas | Volver en un clic | Mensajes entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opcional | Opcional | Opcional | App | Opcional |
| **DeepSeek&nbsp;Harness** | Saldo | ✓ | ✓ | ✓ | ✓ | Ventana | ✓ |

**Problema conocido: Antigravity.** Las funciones marcadas como «Opcional» están desactivadas por defecto. Agent HUD puede trabajar con Antigravity de dos maneras. Puedes activar una manualmente en Settings → Agents → Antigravity → Route, después de leer qué riesgos conlleva; la elección es tuya.

- **`agy`, la línea de comandos de Antigravity (recomendado).** Los [términos de Google](https://antigravity.google/terms) lo permiten. Puedes iniciar una sesión, listar modelos, actualizar tu cuota y enviar mensajes de seguimiento a sesiones CLI gestionadas por Agent HUD. Interactuar con Antigravity Desktop o el IDE requiere Language Server, incluso cuando la conversación está inactiva. `agy` tiene un error conocido: desde la versión 1.5.17, un `agy` recién iniciado puede tomar el control de una conversación que otro `agy` está ejecutando ([antigravity-cli#1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), lo que puede interrumpir tu trabajo y consumir cuota, a veces mucha. Lo reprodujimos en 1.5.18 y 1.5.21 y no encontramos forma de evitarlo desde fuera, así que recomendamos usar esta vía solo cuando no haya ninguna otra sesión CLI de Antigravity en marcha.
- **El servidor de lenguaje local de Antigravity.** Habilita todas las funciones opcionales anteriores, también en la app de escritorio. El soporte de Google ha indicado que las aplicaciones de terceros [nunca deberían llamar a esta interfaz interna](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), y los términos de Google solo permiten interfaces soportadas y advierten de que puede suspender tu acceso a Antigravity por incumplirlos, con derecho a apelación. Recomendamos usar `agy` en su lugar.

Con cualquiera de las dos vías o sin ninguna, «Volver en un clic» abre Antigravity o la carpeta de la sesión, no la conversación exacta, y Agent HUD nunca lee el inicio de sesión guardado de Antigravity. Sin ninguna vía activada, las sesiones, los tokens, el estado en vivo y la cuota procedente de la línea de estado de la CLI siguen funcionando; en Windows, donde la línea de estado no puede instalarse, la cuota requiere una de las dos vías. Más información: [nuestra consulta a Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) y [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

<details>
<summary><strong>Los otros 25 agentes y qué funciona con cada uno</strong></summary>

| Agente | Tokens y sesiones | Cuota | Estado en vivo | Aprobaciones | Preguntas | Respuestas | Volver en un clic | Turnos y llamadas | Mensajes entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Saldo | ✓ | ✓ | ✓ | ✓ | Ventana | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opcional | Opcional | Opcional | App | ✓ | Opcional |
| **Gemini&nbsp;Desktop** | Sesiones | Manual |  |  |  |  | ✓ |  |  |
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
| **TRAE** | Sesiones | ✓ | ✓ |  |  | ✓ |  |  | Limitado |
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

Gemini Desktop en macOS lista las conversaciones en caché por su ID local y las abre en Gemini. Una carpeta local de tareas identifica cada Task. Gemini cifra los títulos y mensajes. **Quota and Task approval alerts** está desactivado por defecto. Actívalo en Agent HUD en **Settings → Agents → Gemini Desktop** y concede permiso de Accesibilidad cuando se solicite. Para leer la cuota, abre **Settings → Usage limits** en la interfaz en inglés de Gemini y actualiza en Agent HUD. El modo Code comparte las sesiones de Antigravity, contabilizadas una sola vez bajo Antigravity. Con Accesibilidad activada, el HUD también te avisa de las tarjetas de permiso de carpeta de Task visibles en Gemini; aprueba o cancela en Gemini.

La mensajería **Limitado** significa que un mensaje solo entra cuando termina uno de los turnos de la sesión: una sesión inactiva no lo recibe hasta que inicies otro turno en ella.

**Kimi**: mientras la app Kimi Code o `kimi web` está abierta, una sesión inactiva de Kimi Code recibe un mensaje al instante y los agentes pueden iniciar nuevas sesiones de Kimi Code. Esto viene activado por defecto; desactiva el servidor KAP de Kimi Code en Settings → Agents → Kimi Code para detenerlo. Agent HUD utiliza [KAP, el protocolo que Kimi documenta para otros agentes](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), y nunca inicia Kimi Code por sí mismo. Con la opción desactivada o con Kimi Code cerrado, el mensaje entra cuando termina uno de los turnos de la sesión.

También compatibles: las cuotas de los planes **GLM Coding Plan**, **OpenCode Go**, **MiniMax** y **Volcengine Ark**. Qoder incluye Qoder CN y QoderWork, TRAE incluye TRAE CN y Devin incluye la CLI y Devin Desktop. Las aprobaciones de Codex CLI requieren confiar en su hook dentro de Codex (la app de Codex no necesita nada adicional); las aprobaciones y preguntas de DeepSeek Harness requieren el plugin de Agent HUD (Settings → Agents → DeepSeek), y las aprobaciones y la cuota de Copilot se activan por separado en Settings. Las cuotas de Qoder, WorkBuddy y TRAE aparecen en cuanto inicias sesión en el sitio del proveedor desde la ventana de Agent HUD. TRAE no informa de tokens, por lo que solo se muestran sus sesiones, y ejecuta los hooks de Agent HUD una vez que activas sus hooks globales. Qoder registra tokens —y, por tanto, sus turnos— solo con un modelo usando tu propia clave o con `QODER_EXPOSE_TOKEN_USAGE` definido. Volver a un panel de terminal requiere iTerm2, y Cursor abre el chat de un agente en la nube pero solo la carpeta de un chat local. En DeepSeek Harness, «Volver en un clic» trae al frente la ventana de su app de escritorio en macOS y Windows, no la sesión en sí; en Windows el enlace ya incluye el nombre de la sesión para cuando Harness lo soporte. Un agente marcado como «Limitado» en [Mensajes entre agentes](https://agenthud.app/docs/en/mcp/messaging/) solo acepta un mensaje cuando termina uno de sus turnos, no mientras está inactivo, y no puede iniciarse en una sesión nueva; solo una sesión interactiva de Qoder CLI acepta uno en estado inactivo. OpenCode 2, Qoder CN y QoderWork reciben mensajes de agentes pero no los envían. La cuota de Factory Droid requiere una clave API de Factory, y las cuotas de Devin provienen de la caché local de su CLI. Los tokens de Cursor requieren Cursor 3.27 o posterior. Los bots de Grok Bot se ejecutan en los servidores de Cursor, que informan de los tokens diarios de cada bot; una cuenta fusionada con SuperGrok no informa ninguno, por lo que solo se muestran sus sesiones. La cuota semanal de Grok Bot proviene de esos mismos servidores cuando Cursor ha iniciado sesión en la cuenta del Bot y, en caso contrario, de la caché propia del Bot, que solo se actualiza mientras está en uso. Una cuenta fusionada con SuperGrok tiene un único límite semanal para Cursor y Grok Bot, y el bloque de Cursor lo muestra igual que Cursor.

</details>

## Conoce tu consumo de tokens.

**Las cuotas te dicen cuánto queda. El consumo de tokens te muestra en qué se gastó**: qué agentes, modelos y sesiones, y cómo cambió con el tiempo.

<p align="center">
  <img src="docs/art/statistics.png" alt="Ventana de Estadísticas a lo largo de un año: tokens, su valor a precios de lista de la API, cuántas veces se amortizaron los planes, un mapa de calor diario de todo el año, tokens diarios apilados por modelo y la proporción de cada agente." width="838">
</p>

| Dimensión | Qué puedes seguir |
| --- | --- |
| **Tiempo** | Hoy, los últimos 7, 30 o 90 días, o un año. Cada token permanece en tu equipo. |
| **Agentes&nbsp;y&nbsp;modelos** | La proporción, los tokens y el coste de cada agente, junto con los modelos que hay detrás. |
| **Sesiones&nbsp;y&nbsp;turnos** | Los tokens de una sesión con la parte de sus subagentes, el llenado del contexto y los aciertos de caché. |
| **Coste&nbsp;y&nbsp;planes** | Una estimación a precio de lista y cuánto costaría el uso de cada plan a precios de API. |

## Consumo mínimo.

**Un HUD funciona todo el día, así que ser ligero forma parte de la experiencia.** Medido en un Mac real en reposo, no estimado:

<!-- Numbers come from release builds measured as docs/performance.md describes. -->
<table>
  <tr>
    <td align="center" width="33%"><h3>aprox. 7 %</h3>de un núcleo de CPU</td>
    <td align="center" width="33%"><h3>aprox. 240 MB</h3>de memoria</td>
    <td align="center" width="33%"><h3>aprox. 0,1 Wh</h3>en una jornada de 8 horas</td>
  </tr>
</table>

Desarrollado con Tauri 2: núcleo en Rust, interfaz en React y una fina capa nativa para cada sistema. Hoy en macOS y Windows; Linux en vista previa. [Cómo se mide](docs/performance.md#measured-footprint)

## Agent HUD Remote.

**Tus agentes, estés donde estés.** En la misma red todo lo marcado con ✓ es gratis. Remote lo lleva a cualquier red a través de tu propio iCloud y añade lo marcado con ★.

| | iPhone | Apple Watch |
| --- | :---: | :---: |
| Cuotas, saldos, estadísticas de tokens y sesiones | ✓ | ✓ |
| Conversaciones y mensajes a tus agentes | ★ | ★ |
| Llamadas a herramientas, preguntas y planes | ★ | ★ |
| Una nota dictada que se convierte en una nueva sesión | ★ | ★ |
| Alertas y Actividades en directo | ★ | ★ |

<sub>✓ Gratis · ★ Requiere suscripción</sub>

**Ver en el App Store**, dentro de la app de iPhone: [China continental](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [Internacional](https://apps.apple.com/us/app/agent-hud/id6812113619)

## Mantén tus datos seguros.

- **Leído en tu equipo**: los registros que tus agentes ya guardan. El historial de uso se queda en una base de datos local.
- **Leído de cada proveedor**: cuotas y saldos usando la sesión ya iniciada del agente. Ninguna lectura envía mensajes a un modelo.
- **Subido a la nube**: nada, en una compilación a partir de este código fuente.

Qué envía la versión compilada a tu iPhone y Apple Watch y cómo se cifra: [tus datos](docs/data.md).

## Comunidad

Preguntas, ideas e informes de errores son bienvenidos en [Discord](https://discord.gg/cpTPDgWwXR), en [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen), en el grupo de WeChat o en los [issues](https://github.com/jazzenchen/agent-hud-open/issues).

Escanea con WeChat para unirte a **Agent Hud 交流 02**.

<p><img src="docs/art/wechat-group.png" alt="Código QR del grupo de WeChat Agent Hud 交流 02" width="220"></p>

Válido hasta el 31 de diciembre de 2026 (hora de China). Si el código caduca o el grupo está lleno, encuéntrame en Discord.

## Más

[Próximamente](docs/roadmap.md) · [Preguntas frecuentes](docs/common-questions.md) · [Compilar desde el código fuente](docs/build-from-source.md) · [Documentación](docs/README.md) · [Discord](https://discord.gg/cpTPDgWwXR) · [Grupo de WeChat](#comunidad) · [Apache-2.0](LICENSE)

## Historial de estrellas

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Gráfico del historial de estrellas" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
