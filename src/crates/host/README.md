# Tauri desktop host

The [desktop entry point](../../apps/desktop/src-tauri/src/main.rs) calls `agent_hud_host::run_with_context(tauri::generate_context!(), None)`. The [host library](src/lib.rs) supplies desktop defaults through `HostOptions`. A product build can pass a [`ProductExtension`](src/extension.rs) to add features such as web routes and update notices.

[`native_request`](src/requests.rs) dispatches page requests to the embedded Rust runtime, display preferences, local services and any product extension. The [service](src/service.rs) owns the collector, hooks and phone sharing. The [coordinator](src/coordinator.rs) manages HUD windows and presentation independently of Settings. Shared display rules live in [`agent-hud-hud`](../hud).

## Application windows

| Window | Creation and lifetime |
| --- | --- |
| Settings (`main`) | [Tauri configuration](../../apps/desktop/src-tauri/tauri.conf.json) sets the initial size to 960 × 720 and the minimum to 880 × 560. `hud_show_main` opens or focuses it. |
| Statistics (`statistics`) | [`open_statistics`](src/auxiliary.rs) opens `index.html?window=statistics` on demand at 1080 × 776, minimum 720 × 560. It can target a session or tab. |
| HUD (`hud-*`) | The [planner](src/hud/plans.rs) creates an independent window for each configured display. Closing Settings or Statistics leaves these windows running. |

Closing Settings or Statistics destroys that window and its page. Opening it again creates a new page. [Window activity](src/activity.rs) controls event subscriptions. Pages refresh their snapshot, display preferences, geometry and bot directions when they become active again.

The [tray](src/tray.rs) provides native menu actions and projects usage from the primary display. macOS and Windows use a flat menu. Linux can group longer lists into submenus. When the product supplies browser routes, **Open workbench** offers the desktop Sessions page and the available browser options. The product handles opening a browser route.

## Per-screen HUD windows

Each HUD has its own geometry, interactive regions, drag state and pointer worker. It starts without keyboard focus. A text field can request a temporary focus lease on supported hosts.

[`hud_monitors`](src/hud/displays.rs) reports display identity, physical bounds and work area, scale, primary status, `floatingDrag` and hardware notch measurements where available. Use `screenId` to address a HUD. `index` is valid only for the current display list.

| Host | Display identity |
| --- | --- |
| macOS | A display UUID supplies `persistentId` and `screenId`. Without a UUID, the session key is `display:<CGID>`. |
| Windows | An unambiguous monitor device path gives `windows-display:<normalized-device-path>`. Missing, duplicate or mirrored paths fall back to a session key. A driver or connection change can change the path. |
| Linux | `monitor:<index>` is a session key. `persistentId` is null. |

The native window label is `hud-` followed by the UTF-8 hex encoding of `screenId`. Its URL is `index.html?surface=hud&screen=<URL-encoded screenId>`. The HUD page reads its own screen ID from this URL and makes the document background transparent. Capabilities include the `hud-*` window pattern for event permissions.

The planner combines current display measurements with saved placement, the configured panel width, strip contents and visibility. Native measurements remain transient. Settings can close while the host continues to replan windows.

## Measured display geometry

[`HudGeometry`](src/hud/types.rs) is returned by `hud_geometry` and published through `hud:geometry`. The [frontend hook](../../packages/app/src/lib/use-hud-geometry.ts) subscribes before requesting initial values and tracks revisions per screen. A late response must never overwrite a newer event.

- On macOS, `global-logical-top-left` uses one global plane in logical points. AppKit supplies safe-area and auxiliary-area measurements for the notch. `notchInViewport` locates it relative to the canvas.
- On Windows and Linux, `monitor-scaled-physical-top-left` divides physical coordinates by the selected monitor's scale. Compare rectangles within a single measurement. A mixed-DPI desktop can use different scales on adjacent screens.
- `placementConstrained` records a placement mismatch. `followsDepth` tells the page whether the native frame follows [`hud_set_depth`](src/hud/depth.rs). On supported hosts the page can request the whole canvas before opening the panel.

A registered HUD caller can query only its own owner, with no arguments or with its matching `screenId`. Settings/Statistics can request a particular `screenId` or current `monitorIndex`; without a selector, they receive null. An owner that has not produced geometry also returns null. Native state is saved before the geometry event is emitted.

## Interactive regions and dragging

Each [HUD page](../../packages/app/src/HUDSurface.tsx) reports its interactive rectangles through [`hud_report_regions`](src/hud/input.rs). The host derives the owner from the calling window. The page converts between CSS and host units with [the zoom helpers](../../packages/app/src/lib/hud-units.ts).

A region report samples the pointer and returns `regionCount`, `ignoreCursor`, `pointerPolling` and `pointer`. The [pointer hook](../../packages/app/src/lib/use-hud-pointer.ts) coalesces updates and ignores stale responses after a newer `hud:pointer` event. Unavailable button and modifier values remain null. A stationary pointer can enter a region when the layout changes.

The worker polls at 16 ms during a drag or just outside a nearby region, 32 ms in ordinary visible operation and 500 ms while hidden. These are scheduling intervals. Each platform supplies its own pointer measurements.

1. The frontend recognizes a 300 ms hold or 6-point movement and calls [`hud_drag_start`](src/hud/drag.rs) with the original grip, strip, edge, mode and run lengths.
2. The host tracks movement and release. [Placement](src/hud/snap.rs) uses the nearest edge and the original grip fraction for a docked HUD. An exact tie keeps the original edge. Near a hardware notch the dock's center and pointer height determine whether it snaps into the notch. A floating drag uses normalized `x` and `y` positions within the work area.
3. `hud:drag-preview` carries the proposed placement, including `floatingPosition` where applicable. Previewing does not save preferences. On release the host applies the placement and emits `hud:drag-end`. Cancellation restores the prior configuration when the display is still connected.

## Disconnect and reconnect

The host publishes `hud:monitors` when the display list changes. It stops disconnected owners, releases their input state and destroys their windows. The presentation store retains the saved layout. When a persistent display ID returns, the planner can restore its settings using its new monitor index. Session-only IDs cannot guarantee that match across launches.

## Platform boundaries and validation

| Host | Window and input behavior |
| --- | --- |
| [macOS](src/hud/macos.rs) | A [Tao patch](https://agenthud.app/docs/en/developers/architecture/) creates a nonactivating panel for the HUD. AppKit places the panel and controls temporary text focus. The full WebView canvas can remain in place while the native frame clips it. |
| [Windows](src/hud/windows.rs) | The HUD docks inside the work area to avoid the taskbar. Win32 supplies pointer state and temporary text focus. The host restores the topmost order of visible HUD windows after display changes. |
| [Linux X11](src/hud/linux/pointer.rs) | The host reads the X11 pointer and button state for floating drag within the work area. Placement and stacking depend on the window manager. |
| [Linux Wayland](src/hud/linux.rs) | With layer-shell, the overlay covers its output and accepts input in reported regions. GTK pointer and button events drive hover and drag. Compositors without layer-shell cannot place the edge HUD. `GDK_BACKEND=x11` selects the X11 path where available. |

Run `cargo check --locked -p agent-hud-host` from the repository root to check the current target without launching the app. Verify focus, mixed DPI, hotplug, fullscreen placement and window capture separately on each supported desktop. See [build and release](https://agenthud.app/docs/en/developers/build-and-release/).

## Prepared launch routes

Follow [Build from source](https://agenthud.app/docs/en/developers/build-and-release/) for prerequisites and the platform-specific pnpm commands. On macOS and Windows, a development build can update client hooks and MCP entries to point at its own executable when it starts. Keep a stable executable path and quit the running copy before switching builds. Review changed Codex hooks in the client. Linux source builds require explicit integration setup.

## OS operations and owned WebView snapshots

[System settings](src/system/mod.rs) read back launch-at-login status and cache it for subsequent snapshots. macOS uses `SMAppService` and can register at startup when launch at login is enabled. Windows uses a current-user Run entry and Linux uses XDG autostart. The HUD displays alerts in the app.

[`native_capture_webview`](src/capture.rs) accepts only the [`hud-picture` window](src/picture.rs). macOS uses WKWebView, Windows uses WebView2 and Linux uses WebKitGTK. The resulting PNG contains only that WebView. The [MCP screenshot tool](../../apps/mcp/README.md#hud-tools) masks accounts and omits session titles.
