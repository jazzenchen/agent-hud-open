import { FormatProvider } from "@agent-hud/ui/format-context";
import { lazy, Suspense, useMemo, type ReactNode } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { toast } from "sonner";
import {
  PanelServicesProvider,
  type FooterAction,
  type PanelServices,
} from "@agent-hud/hud/PanelContext";
import { useHUD } from "./lib/use-hud";
import { useWindowActivity } from "./lib/use-window-activity";
import { useBotDirections } from "./lib/use-bot-directions";
import type { HUDScreenContext } from "./lib/hud-config-store";
import { useHUDConfig } from "./lib/use-hud-config";
import { useHUDGeometry } from "./lib/use-hud-geometry";
import { useSelectedScreen } from "./lib/use-selected-screen";
import { useRequestDeliveryToasts } from "./lib/use-request-delivery-toasts";
import { useWindowTheme } from "./lib/use-window-theme";
import { storageKeys } from "./lib/storage-keys";
import { withAppDraft } from "./lib/app-draft";
import { useWebLinks } from "./lib/use-web-links";
import type { HUDConfig } from "@agent-hud/hud/model";
import { snapshotLanguage } from "@agent-hud/ui/format";
import type { AgentPluginItem } from "./settings/agent-plugins/types";
import type { AppExtensionPage } from "./settings/pages";
import type { ProductGuide } from "./guide/plan";
import { SettingsWindow } from "./settings/SettingsWindow";
import { SourceMenu } from "./SourceMenu";
import { StatisticsWindow } from "./StatisticsWindow";
import { hudEndsLink } from "./lib/hud-ends-link";
import { hudInspect } from "./lib/hud-inspect";
import { hudHeld } from "./lib/hud-held";
import { useHUDGlassService } from "./lib/hud-glass";
import "./lib/animation-handlers";

// Windows load their own views. Statistics does not need the shader/bot renderer,
// and a resting HUD does not need the historical charts and settings panes.
const NativeHUDSurface = lazy(() => import("./HUDSurface"));

export interface AppProps {
  extensionPages?: AppExtensionPage[];
  /** Rows a product build adds to a client's page on Agents, and agent tools of its own. */
  agentPlugins?: AgentPluginItem[];
  /** What the product adds to the guide: its news and its Settings steps. */
  guide?: ProductGuide;
  /** The product's own buttons in the HUD panel's footer: a hook, given the
   * way to ask the product, that answers the buttons to show now. */
  useFooterActions?: (
    request: (method: string, params?: unknown) => Promise<unknown>,
  ) => FooterAction[];
  productName?: string;
  version?: string;
}
const PictureView = lazy(() => import("./HUDPicture"));
const WidgetView = lazy(() => import("./HUDWidget"));
const MarkWindow = lazy(() => import("./mark/MarkWindow"));
const GlassLab = lazy(() => import("./glass-lab/GlassLab"));
const noFooterActions = (): FooterAction[] => [];
export default function App(props: AppProps = {}) {
  const parameters = new URLSearchParams(location.search);
  if (parameters.get("surface") === "picture") return <PictureView />;
  if (parameters.get("surface") === "widget") return <WidgetView />;
  if (parameters.get("window") === "glass-lab")
    return (
      <Suspense fallback={null}>
        <GlassLab />
      </Suspense>
    );
  return <AppContent {...props} />;
}
function AppContent({
  extensionPages = [],
  agentPlugins = [],
  guide,
  useFooterActions = noFooterActions,
  productName = "Agent HUD",
  version = "0.1.0",
}: AppProps) {
  const parameters = new URLSearchParams(location.search);
  const surface = parameters.get("surface") === "hud";
  const statistics = parameters.get("window") === "statistics";
  const mark = parameters.get("window") === "mark";
  const settings = !surface && !statistics && !mark;
  // The app plans the HUD windows, draws the menu bar and directs the Bots
  // itself. A page listens only while its window is on screen, and reads what
  // it missed when it is back.
  const windowActive = useWindowActivity();
  const {
    snapshot: collectedSnapshot,
    loading,
    error,
    demo,
    refresh,
    act,
  } = useHUD({
    active: windowActive,
  });
  const extensionRequest = (method: string, params: unknown = {}) =>
    act("extension", { method, params });
  const footerActions = useFooterActions(extensionRequest);
  const surfaceScreenId = surface
    ? (parameters.get("screen") ?? "")
    : undefined;
  const { geometries, monitors, zoom } = useHUDGeometry(
    surfaceScreenId,
    windowActive,
  );
  const { selectedId, selectScreen } = useSelectedScreen(
    surfaceScreenId,
    monitors,
    settings,
  );
  const screenContexts = useMemo<HUDScreenContext[]>(
    () =>
      monitors.map((monitor) => ({
        id: monitor.screenId,
        monitorIndex: monitor.index,
        hasNotch: monitor.notch !== null,
      })),
    [monitors],
  );
  const {
    config: storedConfig,
    store,
    ready,
    update: updateConfig,
    presentation,
    setLayout,
    setSource,
    saveDraft,
    discardDraft,
    releaseHold,
    createWidget,
    deleteWidget,
    restoreWidget,
  } = useHUDConfig(selectedId, screenContexts, windowActive);
  const snapshot = useMemo(
    () => withAppDraft(collectedSnapshot, store.appDraft),
    [collectedSnapshot, store.appDraft, store.sources],
  );
  useRequestDeliveryToasts(snapshot, settings && windowActive);
  useWebLinks((url) => act("open_link", { url }));
  const botDirections = useBotDirections(surface && windowActive);
  const measured = geometries[selectedId] ?? null;
  const selectedMonitor = monitors.find(
    (monitor) => monitor.screenId === selectedId,
  );
  const config: HUDConfig = {
    ...storedConfig,
    // One Appearance for the app: its windows, the menu bar and every
    // screen's HUD and panel.
    appearance: snapshot?.settings.appearance ?? storedConfig.appearance,
    hasNotch: measured?.hasNotch ?? Boolean(selectedMonitor?.notch),
    notchWidth: measured?.notch?.width ?? selectedMonitor?.notch?.width ?? 200,
    notchHeight:
      measured?.notch?.height ??
      selectedMonitor?.notch?.height ??
      measured?.menuBarHeight ??
      24,
  };
  const glowHidden = presentation?.glowHidden ?? false;
  const hudVisible = snapshot?.settings.hudVisible !== false;
  const { theme, ink } = useWindowTheme(
    snapshot,
    store,
    monitors,
    surface,
    statistics,
  );
  // SettingsWindow still takes Chinese or not.
  const sourceMenu = <SourceMenu hudVisible={hudVisible} act={act} />;
  const hudGlass = useHUDGlassService(surface);
  const panelServices: PanelServices = {
    footerActions: surface ? footerActions : undefined,
    sources: snapshot?.sourcePreferences ?? store.sources,
    ends: surface ? hudEndsLink : undefined,
    inspect: surface ? hudInspect : undefined,
    held: surface ? hudHeld : undefined,
    glass: hudGlass,
    openSession: async (session) => {
      try {
        await act("open_session", { id: session.id });
        return true;
      } catch {
        return false;
      }
    },
    query: (method, params) => act(method, params),
    readImage: (src) =>
      isTauri()
        ? invoke<string>("hud_read_image", { path: src })
        : Promise.resolve(src),
    saveAsWidget:
      surface && isTauri() && navigator.userAgent.includes("Mac")
        ? () => createWidget(selectedId)
        : undefined,
    refresh: () => refresh(),
    openSettingsPage: (page) => {
      if (isTauri()) void invoke("hud_show_main", { page });
    },
    openClient: (source) => {
      void act("open_client", { source }).catch((failure) =>
        toast.error(String(failure)),
      );
    },
    webSignIn: (provider, host) => {
      // The HUD has no place for a failure, so it shows as a toast.
      if (isTauri())
        void invoke("web_sign_in", { provider, host }).catch((failure) =>
          toast.error(String(failure)),
        );
    },
    // The Statistics window keeps its own tab and session; the HUD and
    // Settings only ask it to show one.
    selectSession: (session) => {
      if (isTauri()) {
        void invoke("open_statistics", { sessionId: session.id });
      }
    },
    selectProvider: (provider) => {
      const payload = { provider, at: Date.now() };
      localStorage.setItem(
        storageKeys.highlightProvider,
        JSON.stringify(payload),
      );
      if (isTauri()) {
        void emit("statistics:provider", payload);
      }
    },
    draft: {
      unsaved: Boolean(
        presentation &&
        (presentation.drafts.app ||
          presentation.drafts.styles.includes(selectedId) ||
          presentation.drafts.styles.includes("all") ||
          presentation.drafts.panelSurfaces?.includes(selectedId) ||
          presentation.drafts.panelSurfaces?.includes("all") ||
          presentation.drafts.layouts.includes(selectedId) ||
          (!presentation.layouts[selectedId] &&
            presentation.drafts.layouts.includes("all"))),
      ),
      layout: !presentation
        ? null
        : presentation.drafts.layouts.includes(selectedId) ||
            presentation.drafts.panelSurfaces?.includes(selectedId)
          ? "screen"
          : (!presentation.layouts[selectedId] &&
                presentation.drafts.layouts.includes("all")) ||
              presentation.drafts.panelSurfaces?.includes("all")
            ? "shared"
            : null,
      style: Boolean(
        presentation?.drafts.styles.includes(selectedId) ||
        presentation?.drafts.styles.includes("all"),
      ),
      app: Boolean(presentation?.drafts.app),
      heldUntil: presentation?.holds[selectedId] ?? null,
      save: () => saveDraft(),
      discard: () => discardDraft(),
      release: () => {
        void releaseHold();
      },
    },
  };
  // Every formatter below takes the interface language and calendar from here.
  const provide = (node: ReactNode) => (
    <FormatProvider
      setting={snapshotLanguage(snapshot)}
      quotaDisplay={snapshot?.settings.quotaDisplay}
    >
      {node}
    </FormatProvider>
  );
  if (surface)
    return provide(
      snapshot && ready && selectedId ? (
        <PanelServicesProvider value={panelServices}>
          <NativeHUDSurface
            glowHidden={glowHidden}
            botDirections={botDirections}
            screenId={selectedId}
            snapshot={snapshot}
            config={config}
            geometry={measured}
            zoom={zoom}
            monitors={monitors}
            action={act}
            updateConfig={updateConfig}
            demo={demo}
            guide={guide}
          />
        </PanelServicesProvider>
      ) : null,
    );
  if (mark) return provide(<MarkWindow theme={theme} />);
  if (statistics)
    return provide(
      <StatisticsWindow
        snapshot={snapshot}
        theme={theme}
        ink={ink}
        act={act}
        windowActive={windowActive}
        demo={demo}
        error={error}
        refresh={refresh}
      />,
    );
  const settingsProps = snapshot
    ? {
        snapshot,
        config,
        update: updateConfig,
        action: act,
        active: windowActive,
      }
    : null;
  const physicalHudKeys = new Set([
    "mode",
    "edge",
    "offset",
    "notchOut",
    "hidden",
    "hidesInFullScreen",
  ]);
  const hasHudOverrides =
    selectedId !== "all" &&
    Object.keys(store.screens[selectedId] ?? {}).some(
      (key) => !physicalHudKeys.has(key),
    );
  const hasPanelSurfaceOverrides =
    selectedId !== "all" &&
    Object.keys(store.panelSurfaces?.[selectedId] ?? {}).length > 0;
  const widgetActions = isTauri()
    ? {
        create: (screen = selectedId) => createWidget(screen),
        restore: (id: string, targetScreen: string) =>
          restoreWidget(id, targetScreen),
        remove: (id: string) => deleteWidget(id),
      }
    : undefined;
  return provide(
    <PanelServicesProvider value={panelServices}>
      <SettingsWindow
        extensionPages={extensionPages}
        guide={guide}
        agentPlugins={agentPlugins}
        productName={productName}
        version={version}
        theme={theme}
        demo={demo}
        sourceMenu={sourceMenu}
        error={error}
        loading={loading}
        refresh={refresh}
        snapshot={snapshot}
        settingsProps={settingsProps}
        extensionRequest={extensionRequest}
        ready={ready}
        selectedId={selectedId}
        monitors={monitors}
        selectScreen={selectScreen}
        layout={config.panelLayout}
        onLayout={(layout) => setLayout(layout)}
        hasHudOverrides={hasHudOverrides}
        hasPanelSurfaceOverrides={hasPanelSurfaceOverrides}
        widgets={store.widgets ?? []}
        widgetActions={widgetActions}
        preferences={store.sources ?? {}}
        onPreferences={setSource}
      />
    </PanelServicesProvider>,
  );
}
