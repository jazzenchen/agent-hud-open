<h1 align="center">Agent HUD</h1>

<p align="center">
  <strong>An open-source orchestrator for your agents.</strong><br>
  Coordina tus agentes de programación en un solo espacio de trabajo y gestiona sesiones, permisos y consumo desde varios dispositivos.
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/321411?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-321411" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/321411" alt="GitHub Trending · #3 Repository Of The Day · Trendshift" width="250" height="55"/></a>
</p>

<p align="center">
  <a href="#instalación"><img src="docs/badges/macos.svg" alt="macOS 14+" height="22"></a>
  <a href="#instalación"><img src="docs/badges/windows-linux.svg" alt="Windows · Linux Preview" height="22"></a>
  <a href="#aplicaciones-móviles"><img src="docs/badges/ios-watch.svg" alt="iPhone · Apple Watch" height="22"></a>
  <a href="#aplicaciones-móviles"><img src="docs/badges/android.svg" alt="Android 8.0+" height="22"></a><br>
  <a href="#communication"><img src="docs/badges/mcp.svg" alt="MCP" height="22"></a>
  <a href="#extensiones-del-navegador"><img src="docs/badges/chrome.svg" alt="Chrome" height="22"></a>
  <a href="https://agenthud.app/docs/en/developers/architecture/"><img src="docs/badges/rust-tauri.svg" alt="Rust · Tauri 2" height="22"></a>
  <a href="LICENSE"><img src="docs/badges/license.svg" alt="Apache-2.0" height="22"></a>
</p>

<p align="center">
  <a href="https://agenthud.app/mac"><img src="docs/buttons/mac.svg" alt="Descargar Agent HUD para Mac" width="180" height="36"></a>
  <a href="https://agenthud.app/windows"><img src="docs/buttons/windows.svg" alt="Download for Windows" width="162" height="36"></a>
  <a href="https://apps.apple.com/app/id6812113619"><img src="docs/buttons/app-store.svg" alt="App Store: iPhone y Apple Watch" width="138" height="36"></a>
  <a href="https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1"><img src="docs/buttons/android-beta.svg" alt="Android Beta APK" width="149" height="36"></a>
  <a href="https://agenthud.app/docs/en/developers/build-and-release/"><img src="docs/buttons/source.svg" alt="Compilar Agent HUD desde el código fuente" width="181" height="36"></a>
</p>

<p align="center">
  <a href="#communication">Communication</a> ·
  <a href="#connectivity">Connectivity</a> ·
  <a href="#continuity">Continuity</a> ·
  <a href="#observability">Observability</a> ·
  <a href="#extensibility">Extensibility</a>
</p>

<p align="center">
  <img src="docs/art/workbench.png" alt="La página de Agent HUD en una ventana del navegador servida desde la propia dirección de este equipo. A la izquierda, las sesiones del equipo agrupadas por proyecto, cada una con el logotipo de su agente, una sesión iniciada desde otra listada debajo y dos marcadas con «1 waiting». En el centro, una conversación de Claude Code con una solicitud para ejecutar las pruebas de checkout y sus botones «Deny» y «Allow», y debajo del cuadro de respuesta las opciones de modelo, pensamiento y permisos. A la derecha, la pestaña «Timeline»: los turnos de la sesión en una línea y sus mensajes con otros agentes ramificándose desde ella, con un «+2» donde se agrupan más ramas. Abajo a la izquierda, la cuota o el saldo de cada agente." width="838"><br>
  <sub>Aplicación de escritorio · Sesiones por proyecto, permisos de herramientas y cronología de respuestas · Datos de ejemplo</sub>
</p>

<p align="center">
  <a href="#instalación">Instalación</a> · <a href="#prompt-de-instalación">Prompt de instalación</a> · <a href="#agentes-compatibles">Agentes compatibles</a> · <a href="https://agenthud.app">Sitio web</a> · <a href="https://agenthud.app/docs/en/">Documentación</a> · <a href="https://discord.gg/cpTPDgWwXR">Discord</a> · <a href="#comunidad">Grupo de WeChat</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <strong>Español</strong> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a>
</p>

## Instalación

Instala Agent HUD en el ordenador que ejecuta tus agentes. Vincula el móvil para consultar las sesiones y el consumo de ese equipo.

| Plataforma | Paquete | Requisitos |
| --- | --- | --- |
| [macOS](https://agenthud.app/mac) | Chip de Apple `arm64.dmg` · Intel `x86_64.dmg` | macOS 14 o posterior |
| [Windows](https://agenthud.app/windows) | `windows-x86_64-unsigned-setup.exe` | Windows 10 u 11, x64 |
| [Linux preliminar](https://agenthud.app/linux) | `.deb` o `.AppImage` | x86_64. AppImage puede requerir FUSE 2. |
| [iPhone y Apple Watch](https://apps.apple.com/app/id6812113619) | App Store | Reloj enlazado con el iPhone |
| [Android Beta](https://github.com/jazzenchen/agent-hud-open/releases/tag/android-v0.1.0-beta.1) | APK firmado, actualizaciones manuales | Android 8.0 o posterior |

Los enlaces de escritorio llevan a GitHub Releases. Elige el paquete en **Assets** y compruébalo con `SHA256SUMS` de la misma versión. Los paquetes de Windows y Linux no están firmados. Android Beta se distribuye en una página independiente.

### Instalación por terminal

En macOS puedes usar Homebrew.

```sh
brew install --cask jazzenchen/tap/agent-hud
```

Con Node.js 20 o posterior, el instalador oficial elige una versión compatible, que puede ser beta, y verifica la descarga antes de instalarla.

```sh
npx @agenthud/install
```

Usa una sola ruta de instalación por equipo. Al iniciarse, Agent HUD registra la ruta de su ejecutable en los hooks de los clientes.

### Prompt de instalación

Entrega estas instrucciones en inglés a un agente de programación con acceso al equipo. Incluyen la aplicación y tres extensiones de Chrome. Elimina de la lista las que no necesites.

<details>
<summary><strong>Install and configure Agent HUD</strong> · Desplegar para copiar el prompt completo</summary>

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

[Instalación y primera sesión](https://agenthud.app/docs/en/getting-started/install/) · [Opciones del instalador](src/apps/installer/README.md) · [Compilar desde el código fuente](https://agenthud.app/docs/en/developers/build-and-release/)

**Código abierto** · La licencia [Apache-2.0](LICENSE) cubre el motor local, el HUD de escritorio, el servidor MCP y el [protocolo de red local](https://agenthud.app/docs/en/developers/local-network-protocol/). La versión distribuida incluye además el espacio web, la vinculación de equipos y Agent HUD Remote.

## Communication

**Mensajes y delegación de tareas**

El servidor integrado de Model Context Protocol (MCP) conecta sesiones de distintos clientes. Un agente puede enviar una tarea a una sesión existente o crear otra en una carpeta permitida. El destinatario trabaja en su propio directorio con sus permisos y responde al mensaje original.

<details>
<summary>Llamadas MCP y estado de entrega</summary>

| Paso | Herramienta | Acción |
| --- | --- | --- |
| Elegir equipo | `list_devices` | Mantén el mismo `device` en las llamadas remotas. En local es opcional. |
| Localizar proyecto | `list_sessions` | Consulta las sesiones y carpetas permitidas. |
| Delegar | `send_message` / `start_session` | Usa una sesión existente o crea otra y guarda el ID del mensaje. |
| Responder | `reply_message` | Asocia el resultado al ID original. |
| Consultar | `get_message` | Recupera el estado y la respuesta. |

La entrega, la ejecución y la respuesta tienen estados independientes. Una tarea entregada puede seguir en cola. Si se agota el tiempo de espera, comprueba el mensaje original antes de reintentar.

En **Ajustes → Agentes → Mensajes entre agentes** puedes configurar la solicitud de respuestas, la entrega durante un turno y las carpetas donde iniciar sesiones.

[Entrega y acuse de recibo](https://agenthud.app/docs/en/mcp/messaging/) · [Guía de MCP](https://agenthud.app/docs/en/mcp/messaging/)

</details>

## Connectivity

**Vinculación y acceso remoto**

Las sesiones y los archivos permanecen en el equipo que ejecuta los agentes. Mantenlo activo y con Agent HUD abierto.

| Acceso | Conexión | Condiciones |
| --- | --- | --- |
| Espacio web | LAN o Tailscale | Gratis. Autoriza cada navegador por separado. |
| Entre equipos | LAN o Tailscale | Tras vincularlos, ambos pueden consultar sesiones y delegar tareas gratis. |
| iPhone y Apple Watch | Misma red | Consumo y resumen de sesiones gratuitos |
| Android Beta | Misma LAN de confianza | Vinculación por QR y sincronización de sesiones y consumo |
| Retransmisión de Agent HUD o iCloud | Internet | Una plaza de Remote por equipo |

Activa **Ajustes → Remoto → Permitir el acceso desde la red local** para conexiones directas. Si la desactivas, se detienen el servidor web local y las conexiones por LAN y Tailscale. Se conservan los vínculos, iCloud y la retransmisión.

<details>
<summary>Autorizar un navegador</summary>

1. En **Ajustes → Workbench → Navegador → Conectar otro navegador** elige el tipo de conexión y pulsa **Mostrar enlace**.
2. Abre el enlace en el navegador de destino o escanea el código con la cámara del móvil.
3. Compara los seis dígitos. Si coinciden, pulsa **Permitir** en el ordenador.

La página local usa HTTP. Ábrela solo en redes de confianza. No necesitas extensiones de Chrome.

</details>

### Vincular dos ordenadores

En **Ajustes → Remoto** copia **Computer link** y pégalo en el otro equipo antes de cinco minutos para conectar. El enlace es de un solo uso. Su caducidad no anula la vinculación. Vincula solo equipos de confianza y elimínalos en **Ajustes → Remoto → Dispositivos**.

### Aplicaciones móviles

<p align="center">
  <img src="docs/art/ios-sessions.png" alt="iPhone · Sesiones" width="32%">
  <img src="docs/art/ios-conversation.png" alt="iPhone · Conversación" width="32%">
  <img src="docs/art/ios-stats.png" alt="iPhone · Estadísticas de uso" width="32%"><br>
  <sub>iPhone · Sesiones · Conversación · Estadísticas de uso · Datos de ejemplo</sub>
</p>

**iPhone y Apple Watch** Un Mac y un iPhone con la misma cuenta de Apple pueden conectarse automáticamente. Para hacerlo a mano, selecciona **Ajustes → Remoto → Conectar un teléfono → Mostrar código QR**, escanea el código en Agent HUD para iPhone y confirma en el ordenador. El reloj usa el iPhone enlazado. [App Store (China continental)](https://apps.apple.com/cn/app/agent-hud/id6812113619) · [App Store (EE. UU.)](https://apps.apple.com/us/app/agent-hud/id6812113619)

**Android Beta** Al abrir la aplicación verás datos de ejemplo. En la misma LAN de confianza, ve a **Ajustes → Conexiones → Escanear para añadir un ordenador** y escanea el código del ordenador. Al vincularse, la app muestra las sesiones y el consumo reales y permite añadir widgets.

### Agent HUD Remote

Remote asigna una plaza a cada ordenador. Según el [cliente](#agentes-compatibles), en iPhone y Apple Watch puedes leer conversaciones, enviar mensajes, gestionar permisos y recibir avisos y actividades en directo.

<details>
<summary>Asignar una plaza y probar otra red</summary>

1. Suscríbete en el iPhone o introduce tu clave de licencia en **Ajustes → Suscripción** en el ordenador.
2. En **Ajustes → Remoto** activa **Usar un puesto para este equipo**. En Mac puedes elegir **Usar iCloud primero**. La retransmisión puede utilizarse para actualizaciones en directo, transferencias o si iCloud no está disponible.
3. Activa los datos móviles del iPhone y comprueba las sesiones recientes y la hora de actualización.

</details>

## Continuity

**Control de la sesión y aprobaciones**

Abre la misma sesión en el escritorio, la web o un móvil autorizado. Revisa el comando y el directorio de una prueba desde el teléfono antes de permitirla o denegarla. Al volver al ordenador verás mensajes, solicitudes de herramientas y cambios de archivos en la cronología.

| Acción | Comportamiento |
| --- | --- |
| Tomar el control | Con **Ajustes → Workbench → Auto take over on send**, tus mensajes activan sesiones inactivas o suspendidas de Claude Code y Codex. Los mensajes entre agentes no activan esta función. |
| Continuar | Conserva el contexto y elige modelo y esfuerzo de razonamiento para el próximo turno. |
| Devolver el control | Tras el intervalo de inactividad, Agent HUD libera la sesión e intenta reabrirla en la aplicación o terminal original. |
| Cancelar envío | Detiene intentos posteriores. Una tarea ya aceptada puede ejecutarse. |

En Claude Desktop los mensajes de otros agentes esperan hasta el final del primer turno. Los pendientes pueden seguir en cola o reenviarse a una nueva sesión sin historial.

<p align="center">
  <img src="docs/art/watch.png" alt="Cuatro pantallas del Apple Watch: grabando una nueva nota; el texto de la nota con el botón «Send to an agent»; elegir «Send to Claude» o «Codex»; la nota marcada con que Codex ha respondido." width="838"><br>
  <sub>Dicta una tarea al Apple Watch, envíala a Codex en el Mac y continúa desde el iPhone</sub>
</p>

## Observability

**Estado, cuotas y costes**

En el borde de la pantalla verás sesiones activas, solicitudes y respuestas. Pasa el puntero para consultar cuotas, reinicios, saldos y tokens de las últimas 24 horas. En clientes compatibles puedes autorizar herramientas y contestar preguntas desde el HUD.

<p align="center">
  <img src="docs/videos/agent-hud-loop.webp" alt="Recorrido por Agent HUD en el notch de un MacBook. El resplandor respira en segmentos de cuota rojos, amarillos y verdes. Al pasar el cursor se abre el panel con las cuotas de Claude y Codex, un saldo de DeepSeek, los tokens de las últimas 24 horas y las sesiones; un clic cambia las cuotas de Claude a tasas de consumo. Después, Claude pide permiso para ejecutar la suite de pruebas y se responde con «Allow once»; su respuesta llega como un aviso «New reply» cuya tarjeta ofrece «Return to session»." width="450"> <img src="docs/videos/simple-mode-tour.webp" alt="Recorrido por el modo Simple en el borde izquierdo de una pantalla. Cinco logotipos de agentes aparecen dentro de anillos de cuota y luego muestran porcentajes y un saldo. Al pasar el cursor sobre un logotipo se muestran sus cuotas en una línea, y un clic abre la tarjeta de Claude con sus límites, tasas de consumo y las barras de tokens de 24 horas. Una solicitud de permiso se responde con «Allow once», aparece un aviso «New reply» con «Return to session» y el HUD se arrastra al borde superior y de vuelta." width="380"><br>
  <sub>Muesca del MacBook y modo flotante en cualquier borde · Datos de ejemplo</sub>
</p>

El resplandor refleja la cuota más consumida de cada agente. Por defecto pasa a amarillo al 70 % y a rojo al 90 %.

### Estadísticas de uso

<p align="center">
  <img src="docs/art/statistics.png" alt="Ventana de Estadísticas a lo largo de un año: tokens, su valor a precios de lista de la API, cuántas veces se amortizaron los planes, un mapa de calor diario de todo el año, tokens diarios apilados por modelo y la proporción de cada agente." width="838">
</p>

| Vista | Indicadores |
| --- | --- |
| Periodo | Hoy, últimos 7, 30 o 90 días o último año |
| Agente y modelo | Tokens, proporción del consumo y coste estimado |
| Sesiones y turnos | Tokens de la sesión principal y subagentes, uso del contexto y aciertos de caché |
| Suscripción | Comparación del coste según la tarifa pública de la API con la suscripción |

Las estimaciones dependen de los precios y registros disponibles. Consulta los cargos reales en la factura del proveedor.

## Extensibility

**Extensiones, complementos locales y eventos**

### Extensiones del navegador

Chrome usa Native Messaging para sincronizar sesiones web, enviar mensajes, iniciar conversaciones, detener la generación y volver a la pestaña original. El host integrado evita tener que instalar un puente Node.js.

| Extensión y código | Sitio | ID de extensión |
| --- | --- | --- |
| [ChatGPT](https://github.com/jazzenchen/agent-hud-chatgpt-chrome) | [chatgpt.com](https://chatgpt.com/) (incluido Dot) | `gmhcfccihngfkpdeacamkohmhlffgjpc` |
| [Gemini](https://github.com/jazzenchen/agent-hud-gemini-chrome) | [gemini.google.com](https://gemini.google.com/) | `ghdejplmhbcoealepahhhciofmoohpna` |
| [Meta Muse](https://github.com/jazzenchen/agent-hud-muse-chrome) | [muse.ai](https://muse.ai/) | `fhbefaecagbbaejnpobgiclkadmmmcfa` |

<details>
<summary>Instalar y verificar</summary>

1. En cada repositorio, elige **Code → Download ZIP** y extrae los archivos en una carpeta permanente.
2. En `chrome://extensions` activa **Modo de desarrollador** y elige **Cargar descomprimida**. Selecciona `extension/` con `manifest.json` y compara los ID.
3. En **Agent HUD → Ajustes → Experimental → Agentes personalizados → Agent plugins** pulsa **Actualizar** y activa el complemento.
4. Inicia sesión y recarga la conversación. Comprueba que el espacio de trabajo abre la pestaña original. Si falta la extensión, revisa el perfil de Chrome.

</details>

### Interfaces de desarrollo

| Interfaz | Función | Referencia |
| --- | --- | --- |
| Complementos de agentes | Informan del estado de sesiones y turnos, reciben tareas y devuelven resultados. Prueba sin conexión con `npm run mock`. | [Ejemplo de Pi](examples/pi-agent/README.md) |
| Eventos | Elige eventos en **Ajustes → Experimental → Plugins personalizados** y recíbelos por comando local o webhook. | [Protocolo y registro](https://agenthud.app/docs/en/extensibility/event-subscriptions/) |
| Herramientas del HUD | Ajusta diseño, componentes y vistas de consumo por MCP. Revisa la vista previa y guarda los cambios. | [Documentación MCP](https://agenthud.app/docs/en/mcp/) |

## Agentes compatibles

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/videos/agent-bots-row-dark.webp">
    <img src="docs/videos/agent-bots-row-light.webp" alt="Los logotipos de los agentes compatibles con Agent HUD en una fila. Una ola recorre la fila: cada logotipo cobra vida en forma de bot y se pone a trabajar, algunos saltan con un signo de exclamación para pedir aprobación y al terminar sonríen y vuelven a ser sus logotipos." width="840">
  </picture>
</p>

Agent HUD detecta los clientes instalados. Aquí se muestran las principales integraciones. La tabla completa detalla los demás clientes y sus limitaciones.

| Agente | Cuota | Estado en vivo | Aprobaciones | Preguntas | Respuestas | Volver en un clic | Mensajes entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | Opcional | Opcional | Opcional | App | Opcional |
| **DeepSeek&nbsp;Harness** | Saldo | ✓ | ✓ | ✓ | ✓ | Ventana | ✓ |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ |

<details>
<summary>Conexiones y permisos de Antigravity</summary>

Agent HUD usa `agy` para sus propias sesiones de CLI. En **Ajustes → Agentes → Antigravity**, revisa por separado los permisos para mensajes de otros agentes y para el servidor de lenguaje local.

- **`agy`, la línea de comandos de Antigravity (recomendado).** Los [términos de Google](https://antigravity.google/terms) lo permiten. Puedes iniciar una sesión, listar modelos, actualizar tu cuota y enviar mensajes de seguimiento a sesiones CLI gestionadas por Agent HUD. Interactuar con Antigravity Desktop o el IDE requiere Language Server, incluso cuando la conversación está inactiva. Las versiones anteriores de `agy` pueden [interrumpir una sesión en curso](https://github.com/google-antigravity/antigravity-cli/issues/1884) y consumir cuota adicional. Agent HUD guarda sus sesiones en una carpeta aparte. [Pruebas con 1.5.22 y 1.6.5](src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
- **El servidor de lenguaje local de Antigravity.** Habilita todas las funciones opcionales anteriores, también en la app de escritorio. El soporte de Google ha indicado que las aplicaciones de terceros [nunca deberían llamar a esta interfaz interna](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602), y los términos de Google solo permiten interfaces soportadas y advierten de que puede suspender tu acceso a Antigravity por incumplirlos, con derecho a apelación. Recomendamos usar `agy` en su lugar.

Con cualquiera de las dos vías o sin ninguna, «Volver en un clic» abre Antigravity o la carpeta de la sesión, no la conversación exacta, y Agent HUD nunca lee el inicio de sesión guardado de Antigravity. Sin ninguna vía activada, las sesiones, los tokens, el estado en vivo y la cuota procedente de la línea de estado de la CLI siguen funcionando. Más información: [nuestra consulta a Google](https://github.com/google-antigravity/antigravity-cli/issues/2053) y [#214](https://github.com/jazzenchen/agent-hud-open/issues/214).

</details>

<details>
<summary>Compatibilidad y limitaciones por cliente</summary>

| Agente | Tokens y sesiones | Cuota | Estado en vivo | Aprobaciones | Preguntas | Respuestas | Volver en un clic | Turnos y llamadas | Mensajes entre agentes |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Claude&nbsp;Code** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **Codex** | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| **DeepSeek&nbsp;Harness** | ✓ | Saldo | ✓ | ✓ | ✓ | ✓ | Ventana | ✓ | ✓ |
| **Antigravity** | ✓ | ✓ | ✓ | Opcional | Opcional | Opcional | App | ✓ | Opcional |
| **Gemini&nbsp;Desktop** | Sesiones | Manual |  |  |  |  | ✓ |  |  |
| **Cursor** | ✓ | ✓ | ✓ |  |  | ✓ | ✓ |  | Limitado |
| **[Grok&nbsp;CLI](docs/grok.md)** | ✓ | ✓ | ✓ | ACP | ACP | ✓ | iTerm | ✓ | ✓ |
| **[Grok&nbsp;Build](docs/grok.md#agents-window)** | ✓ | ✓ | ✓ |  |  | ✓ | Proyecto | Limitado | [macOS](docs/grok.md#agents-window) |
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

**Límites de entrega**

Un agente marcado como «Limitado» en [Mensajes entre agentes](https://agenthud.app/docs/en/mcp/messaging/) solo acepta un mensaje cuando termina uno de sus turnos, no mientras está inactivo, y no puede iniciarse en una sesión nueva; solo una sesión interactiva de Qoder CLI acepta uno en estado inactivo. OpenCode 2, Qoder CN y QoderWork reciben mensajes de agentes pero no los envían.

**Configuración de clientes**

| Cliente | Requisitos y límites |
| --- | --- |
| Codex | Verifica la ruta del hook y autorízalo en Codex CLI para gestionar aprobaciones. |
| DeepSeek Harness | Instala el complemento en **Ajustes → Agentes → DeepSeek** para aprobaciones y preguntas. En macOS y Windows solo se activa la ventana existente. |
| Gemini Desktop | Gemini Desktop en macOS lista las conversaciones en caché por su ID local y las abre en Gemini. Una carpeta local de tareas identifica cada Task. Gemini cifra los títulos y mensajes. El modo Code comparte las sesiones de Antigravity, contabilizadas una sola vez bajo Antigravity. |
| Kimi Code | Mientras la app Kimi Code o `kimi web` está abierta, una sesión inactiva de Kimi Code recibe un mensaje al instante y los agentes pueden iniciar nuevas sesiones de Kimi Code. Esto viene activado por defecto; desactiva el servidor KAP de Kimi Code en Settings → Agents → Kimi Code para detenerlo. Agent HUD utiliza [KAP, el protocolo que Kimi documenta para otros agentes](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html), y nunca inicia Kimi Code por sí mismo. Con la opción desactivada o con Kimi Code cerrado, el mensaje entra cuando termina uno de los turnos de la sesión. |
| GitHub Copilot CLI | Activa las aprobaciones y la consulta de cuota por separado. |
| Cursor | Los tokens de Cursor requieren Cursor 3.27 o posterior. Volver a un panel de terminal requiere iTerm2, y Cursor abre el chat de un agente en la nube pero solo la carpeta de un chat local. |
| Grok Build | En macOS, abre Grok Build para iniciar o continuar un chat de texto en Agent HUD. Es posible que los chats nuevos no aparezcan en la barra lateral de la versión clásica de Agents Window. |
| Qoder, WorkBuddy, TRAE | Las cuotas de Qoder, WorkBuddy y TRAE aparecen en cuanto inicias sesión en el sitio del proveedor desde la ventana de Agent HUD. TRAE no informa de tokens, por lo que solo se muestran sus sesiones, y ejecuta los hooks de Agent HUD una vez que activas sus hooks globales. Qoder registra tokens —y, por tanto, sus turnos— solo con un modelo usando tu propia clave o con `QODER_EXPOSE_TOKEN_USAGE` definido. |
| Factory Droid, Devin | La cuota de Factory Droid requiere una clave API de Factory, y las cuotas de Devin provienen de la caché local de su CLI. |
| Grok Bot | Los bots de Grok Bot se ejecutan en los servidores de Cursor, que informan de los tokens diarios de cada bot; una cuenta fusionada con SuperGrok no informa ninguno, por lo que solo se muestran sus sesiones. La cuota semanal de Grok Bot proviene de esos mismos servidores cuando Cursor ha iniciado sesión en la cuenta del Bot y, en caso contrario, de la caché propia del Bot, que solo se actualiza mientras está en uso. Una cuenta fusionada con SuperGrok tiene un único límite semanal para Cursor y Grok Bot, y el bloque de Cursor lo muestra igual que Cursor. |

**Quota and Task approval alerts** está desactivado por defecto. Actívalo en Agent HUD en **Settings → Agents → Gemini Desktop** y concede permiso de Accesibilidad cuando se solicite. Para leer la cuota, abre **Settings → Usage limits** en la interfaz en inglés de Gemini y actualiza en Agent HUD. Con Accesibilidad activada, el HUD también te avisa de las tarjetas de permiso de carpeta de Task visibles en Gemini; aprueba o cancela en Gemini.

También compatibles: las cuotas de los planes **GLM Coding Plan**, **OpenCode Go**, **MiniMax** y **Volcengine Ark**. Qoder incluye Qoder CN y QoderWork, TRAE incluye TRAE CN y Devin incluye la CLI y Devin Desktop.

</details>

## Comunidad

[GitHub Issues](https://github.com/jazzenchen/agent-hud-open/issues) · [Discord](https://discord.gg/cpTPDgWwXR) · [X (@Jazzen_Chen)](https://x.com/Jazzen_Chen) · [Contribuir](CONTRIBUTING.md)

Incluye sistema operativo, versiones de Agent HUD y del cliente y pasos para reproducir el problema. Retira claves, códigos de vinculación y conversaciones privadas de capturas y registros.

### Grupo de WeChat · Agent Hud 交流 02

<p><img src="docs/art/wechat-group.zh-CN.jpg" alt="Grupo de WeChat · QR" width="232"></p>

Código válido hasta el 7 de enero de 2027 (hora de Pekín). Si caduca o el grupo se llena, usa Discord.

[Hoja de ruta](https://agenthud.app/docs/en/help/coming-soon/) · [Preguntas frecuentes](https://agenthud.app/docs/en/help/compare/) · [Documentación técnica](https://agenthud.app/docs/en/developers/architecture/) · [Etiquetas de versión](https://github.com/jazzenchen/agent-hud-open/tags)

### GitHub Topics

`ai-agents` `claude-code` `codex` `coding-agents` `cursor` `deepseek` `hud` `macos` `notch` `opencode` `rust` `tauri` `token-usage` `windows` `mcp` `vibe-coding` `antigravity` `apple-watch` `menubar` `remote-control`

### Historial de estrellas

<a href="https://www.star-history.com/?repos=jazzenchen%2Fagent-hud-open&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=jazzenchen/agent-hud-open&type=date&legend=top-left" />
 </picture>
</a>
