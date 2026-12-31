import {
  Fragment,
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type ReactNode,
} from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { ArrowLeft, CircleHelp } from "lucide-react";
import { Toaster } from "sonner";
import { Button } from "@agent-hud/ui/components/button";
import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@agent-hud/ui/components/alert";
import type {
  PanelLayout,
  PanelSurface,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import appIcon from "../assets/app-icon.png";
import { SidebarFooter, SidebarMode } from "../SourceMenu";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { LoadingState } from "../LoadingState";
import { ViewErrorBoundary } from "../ViewErrorBoundary";
import type { AgentPluginItem } from "./agent-plugins/types";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import {
  groupTitle,
  pageGroups,
  sidebarPages,
  type AppExtensionPage,
} from "./pages";
import { SettingsNavigation } from "./SettingsNavigation";
import { GuideLayer } from "../guide/GuideLayer";
import type { ProductGuide } from "../guide/plan";
import { openSettingsSteps } from "../guide/steps";
import type { SettingsPaneProps } from "./SettingsPrimitives";
import { ownCaption, WindowCaption } from "../window-caption/WindowCaption";
import { useOverlayScrollbars } from "../lib/use-overlay-scrollbars";
import { usesMacWords } from "../lib/host-os";
import { filterSidebarPages } from "./pages-filter";
import { SidebarSearch } from "./SidebarSearch";

// A resting HUD does not need the settings panes.
const SettingsPane = lazy(() => import("../SettingsPanes"));

type Page = string;
/** Pages that moved: Agent plugins' rows are on each agent's own page, and
 * Messages and Quota are one Agents page. */
const MOVED: Record<string, string> = {
  "agent-plugins": "agents",
  messages: "agents",
  quota: "agents",
};

export type SessionsView = ComponentType<{
  workspace: boolean;
  onWorkspaceChange: (workspace: boolean) => void;
  theme: "dark" | "light";
  onSidebar: (width: number) => void;
  onReady: () => void;
}>;

/** The Settings window: the sidebar of pages, and the chosen page's header
 * and pane. */
export function SettingsWindow({
  sessionsView: Sessions,
  extensionPages,
  guide,
  agentPlugins,
  productName,
  version,
  theme,
  demo,
  sourceMenu,
  hudVisible,
  error,
  loading,
  refresh,
  snapshot,
  settingsProps,
  extensionRequest,
  ready,
  selectedId,
  monitors,
  selectScreen,
  layout,
  onLayout,
  hasHudOverrides,
  hasPanelSurfaceOverrides,
  ownPanelSurface,
  preferences,
  onPreferences,
}: {
  sessionsView?: SessionsView;
  extensionPages: AppExtensionPage[];
  guide?: ProductGuide;
  agentPlugins: AgentPluginItem[];
  productName: string;
  version: string;
  theme: "dark" | "light";
  demo: boolean;
  sourceMenu: ReactNode;
  hudVisible?: boolean;
  error: string | null;
  loading: boolean;
  refresh: () => Promise<unknown>;
  snapshot: Snapshot | null;
  settingsProps: SettingsPaneProps | null;
  extensionRequest: (method: string, params?: unknown) => Promise<unknown>;
  ready: boolean;
  selectedId: string;
  monitors: NativeHUDMonitor[];
  selectScreen: (id: string) => void;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  hasHudOverrides?: boolean;
  hasPanelSurfaceOverrides?: boolean;
  ownPanelSurface?: PanelSurface;
  preferences: Record<string, SourcePreferences>;
  onPreferences: (source: string, patch: SourcePreferences) => Promise<unknown>;
}) {
  const t = useT();
  const { language } = useFormat();
  const allPages = useMemo(
    () => sidebarPages(extensionPages, t, language),
    [extensionPages, t, language],
  );
  // Keep Settings visible during the first themed paint. Once the frame
  // is ready, switching views preserves conversations and drafts.
  const [mode, setMode] = useState<
    "initial" | "opening" | "settings" | "sessions"
  >("initial");
  const sessionsReady = useCallback(() => {
    setMode((current) => (current === "opening" ? "sessions" : current));
  }, []);
  const sidebar = useRef<HTMLElement>(null);
  // Dragging only changes the overlay's geometry. Keep the full settings
  // tree out of the frame loop, even while the settings pane is mounted.
  const resizeSidebar = useCallback((width: number) => {
    const element = sidebar.current;
    if (!element) return;
    element.style.setProperty("--session-width", `${width}px`);
    element.toggleAttribute("data-collapsed", width === 0);
  }, []);
  const inSessions = mode === "sessions";
  const [workspace, setWorkspace] = useState(false);
  const select = (next: "sessions" | "settings") => {
    setMode((current) => {
      const cold = current === "initial" || current === "opening";
      if (next === "sessions" && Sessions) return cold ? "opening" : "sessions";
      return cold ? "initial" : "settings";
    });
  };
  const [filter, setFilter] = useState("");
  const visiblePages = useMemo(
    () =>
      filterSidebarPages(allPages, filter, (group) =>
        groupTitle(group as (typeof pageGroups)[number], t),
      ),
    [allPages, filter, t],
  );
  const mac = usesMacWords(snapshot);
  const [page, setPage] = useState<Page>("overview");
  // On Agents, the client whose page a link opened ("agents/claude"); on a
  // product's page, the part of it a link named ("remote/browser").
  const [agent, setAgent] = useState<string | null>(null);
  // Each visit to a page starts it afresh: choosing the page shown again
  // (Quota, from one agent's quota) goes back to its list.
  const [visit, setVisit] = useState(0);
  // Thin scroll bars that show only while an area scrolls, as Statistics'.
  const [windowRoot, setWindowRoot] = useState<HTMLDivElement | null>(null);
  useOverlayScrollbars(windowRoot);
  // A page by id, or one agent's page; a product page that takes a built-in
  // page's place answers for it.
  const go = (id: string) => {
    if (id === "sessions") setWorkspace(false);
    if (id === "sessions" || id === "settings") return select(id);
    select("settings");
    const [name = "", ...rest] = id.split("/");
    const moved = MOVED[name] ?? name;
    const target =
      extensionPages.find((item) => item.replaces === moved)?.id ?? moved;
    if (!allPages.some((item) => item.id === target)) return;
    setPage(target);
    setAgent(rest.join("/") || null);
    setVisit((count) => count + 1);
  };
  // The running app's own version: a release is stamped with its version when
  // it is built (0.6.0-beta.1), which a product's front end cannot know.
  // `version` stands in outside the app; null until the app has said.
  const [runningVersion, setRunningVersion] = useState<string | null>(
    isTauri() ? null : version,
  );
  useEffect(() => {
    if (!isTauri()) return;
    void getVersion().then(setRunningVersion);
  }, []);
  // A page the host asked for (the update notice opens Updates): taken when
  // Settings starts and whenever the host asks again.
  useEffect(() => {
    if (!isTauri()) return;
    const open = (id: string | null) => {
      if (id) go(id);
    };
    const take = () =>
      void invoke<string | null>("take_settings_page").then(open);
    const subscription = getCurrentWebviewWindow().listen(
      "settings:page",
      take,
    );
    void subscription.then(take);
    return () => void subscription.then((unlisten) => unlisten());
  }, []);
  const currentPage = allPages.find((item) => item.id === page);
  return (
    <SettingsNavigation.Provider value={go}>
      <TooltipProvider delayDuration={400}>
        <div
          ref={setWindowRoot}
          className="apple-app overlay-scrollbars"
          data-theme={theme}
          data-own-caption={ownCaption ? "true" : undefined}
          data-main-view={
            Sessions ? (inSessions ? "sessions" : "settings") : undefined
          }
        >
          <WindowCaption />
          {Sessions && mode !== "initial" && (
            <div
              className="sessions-surface"
              inert={!inSessions}
              aria-busy={mode === "opening"}
              data-tauri-drag-region
            >
              <Sessions
                workspace={workspace}
                onWorkspaceChange={setWorkspace}
                theme={theme}
                onSidebar={resizeSidebar}
                onReady={sessionsReady}
              />
            </div>
          )}
          <aside ref={sidebar} className="apple-sidebar">
            <div className="sidebar-drag-space" data-tauri-drag-region />
            {Sessions &&
              (inSessions ? (
                <SidebarMode
                  workspace={workspace}
                  onWorkspaceChange={setWorkspace}
                />
              ) : (
                <button
                  type="button"
                  className="sidebar-workbench"
                  onClick={() => select("sessions")}
                >
                  <ArrowLeft size={15} />
                  {t("Open workbench")}
                </button>
              ))}
            {!inSessions && (
              <SidebarSearch
                value={filter}
                onChange={setFilter}
                onSubmit={() => {
                  const first = visiblePages[0];
                  if (first) go(first.id);
                }}
                mac={mac}
                t={t}
              />
            )}
            <nav aria-label={t("Settings")} inert={inSessions}>
              {visiblePages.length === 0 ? (
                <div className="sidebar-search-empty">
                  {t("No matching settings")}
                </div>
              ) : (
                pageGroups.map((group) => {
                  const items = visiblePages.filter(
                    (item) => item.group === group,
                  );
                  if (!items.length) return null;
                  return (
                    <div className="sidebar-group" key={group}>
                      {groupTitle(group, t) && (
                        <div className="sidebar-group-title">
                          {groupTitle(group, t)}
                        </div>
                      )}
                      {items.map((item) => {
                        const { id, label, icon: Icon, color } = item;
                        return (
                          <Button
                            key={id}
                            variant="ghost"
                            className={`apple-navigation ${page === id ? "is-selected" : ""}`}
                            onClick={() => go(id)}
                            aria-current={page === id ? "page" : undefined}
                          >
                            <span
                              className="sidebar-symbol"
                              style={{ background: color }}
                            >
                              {item.customIcon ?? (
                                <Icon size={13} strokeWidth={1.9} />
                              )}
                            </span>
                            <span>{label}</span>
                          </Button>
                        );
                      })}
                    </div>
                  );
                })
              )}
            </nav>
            {Sessions ? (
              <SidebarFooter
                onSettings={inSessions ? () => select("settings") : undefined}
                productName={productName}
                version={runningVersion}
              />
            ) : (
              <div className="sidebar-product">
                <img src={appIcon} alt="" width={32} height={32} />
                <div>
                  <strong>{productName}</strong>
                  <span>
                    {runningVersion ?? version} · {demo ? t("Demo") : t("Live")}
                  </span>
                </div>
                {sourceMenu}
              </div>
            )}
          </aside>
          <main className="apple-content" inert={inSessions}>
            <div className="settings-header" data-tauri-drag-region="deep">
              <div className="settings-column">
                <h1>{currentPage?.label}</h1>
                {currentPage?.description ? (
                  <p>{currentPage.description}</p>
                ) : null}
              </div>
            </div>
            <div className="settings-scroll">
              <div className="settings-pane-content settings-column">
                {error && (
                  <Alert variant="destructive">
                    <CircleHelp />
                    <AlertTitle>
                      {t("Couldn’t connect to the runtime")}
                    </AlertTitle>
                    <AlertDescription>{error}</AlertDescription>
                  </Alert>
                )}
                {!settingsProps ? (
                  <LoadingState
                    label={
                      loading
                        ? t("Reading local activity…")
                        : t("The runtime is unavailable")
                    }
                    failed={!loading}
                    retryLabel={t("Retry")}
                    onRetry={() => void refresh()}
                  />
                ) : (
                  // A page that fails to draw shows its error under its own
                  // header; the sidebar stays, and another page clears it.
                  <ViewErrorBoundary key={`${page}:${visit}`}>
                    <Suspense fallback={null}>
                      {extensionPages
                        .find((item) => item.id === page)
                        ?.render({
                          snapshot,
                          request: extensionRequest,
                          section: agent,
                        })}
                      <SettingsPane
                        page={page}
                        settingsProps={settingsProps}
                        ready={ready}
                        selectedId={selectedId}
                        monitors={monitors}
                        selectScreen={selectScreen}
                        layout={layout}
                        onLayout={onLayout}
                        hasHudOverrides={hasHudOverrides}
                        hasPanelSurfaceOverrides={hasPanelSurfaceOverrides}
                        ownPanelSurface={ownPanelSurface}
                        preferences={preferences}
                        onPreferences={onPreferences}
                        agentPlugins={agentPlugins}
                        request={extensionRequest}
                        agent={agent}
                        statusRows={
                          // On the Overview a product's part is rows of its
                          // running card, not sections after the page.
                          page === "overview"
                            ? extensionPages
                                .filter((item) => item.joins === "overview")
                                .map((item) => (
                                  <Fragment key={item.id}>
                                    {item.render({
                                      snapshot,
                                      request: extensionRequest,
                                    })}
                                  </Fragment>
                                ))
                            : undefined
                        }
                      />
                      {/* A product's sections at the foot of a built-in page,
                          spaced as the page's own sections are. */}
                      {extensionPages
                        .filter(
                          (item) =>
                            item.joins === page && item.joins !== "overview",
                        )
                        .map((item) => (
                          <div key={item.id} className="settings-page">
                            {item.render({
                              snapshot,
                              request: extensionRequest,
                            })}
                          </div>
                        ))}
                    </Suspense>
                  </ViewErrorBoundary>
                )}
              </div>
            </div>
          </main>
          <GuideLayer
            snapshot={snapshot}
            hudVisible={hudVisible}
            settingsProps={settingsProps}
            version={runningVersion}
            steps={[...openSettingsSteps, ...(guide?.steps ?? [])]}
            setPage={go}
          />
          <Toaster theme={theme} position="bottom-right" />
        </div>
      </TooltipProvider>
    </SettingsNavigation.Provider>
  );
}
