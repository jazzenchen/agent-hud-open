import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Toaster } from "sonner";
import { Tabs, TabsList, TabsTrigger } from "@agent-hud/ui/components/tabs";
import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
import type { NativeMethod, Session, Snapshot } from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { LoadingState } from "./LoadingState";
import { ViewErrorBoundary } from "./ViewErrorBoundary";
import { useOverlayScrollbars } from "./lib/use-overlay-scrollbars";
import { useAppearance } from "./lib/use-appearance";
import { themeFor } from "./statistics/StatsTheme";
import { PagePlaceholder } from "./statistics/dashboard/Placeholder";
import { ownCaption, WindowCaption } from "./window-caption/WindowCaption";
import appIcon from "./assets/app-icon.png";

// Statistics does not need the shader/bot renderer, nor the settings panes.
const Statistics = lazy(() => import("./Statistics"));
const SessionStatistics = lazy(() => import("./SessionStatistics"));

/** The Statistics window: its Tokens and Sessions tabs, and the tab or
 * session the host asks it to show. */
export function StatisticsWindow({
  snapshot,
  theme,
  ink,
  act,
  windowActive,
  demo,
  error,
  refresh,
}: {
  snapshot: Snapshot | null;
  theme: "dark" | "light";
  /** The look the page's own colours take (useWindowTheme). */
  ink: "dark" | "light";
  act: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  windowActive: boolean;
  demo: boolean;
  error: string | null;
  refresh: () => Promise<unknown>;
}) {
  const t = useT();
  const { language } = useFormat();
  useAppearance(snapshot);
  const [statisticsTab, setStatisticsTab] = useState("tokens");
  const [windowRoot, setWindowRoot] = useState<HTMLDivElement | null>(null);
  useOverlayScrollbars(windowRoot);
  const [selectedSession, setSelectedSession] = useState<Session | null>(null);
  const [usageScroller, setUsageScroller] = useState<HTMLDivElement | null>(
    null,
  );
  useEffect(() => {
    if (!windowActive || !usageScroller || statisticsTab !== "tokens") return;
    const focused = document.activeElement;
    if (focused && usageScroller.contains(focused)) return;
    if (
      focused instanceof HTMLElement &&
      focused.closest('[role="tablist"]') &&
      focused.matches(":focus-visible")
    ) {
      return;
    }
    usageScroller.focus({ preventScroll: true });
  }, [windowActive, usageScroller, statisticsTab]);
  useEffect(() => {
    setSelectedSession(null);
  }, [demo]);
  useEffect(() => {
    if (!isTauri()) return;
    const subscription = getCurrentWebviewWindow().listen<string>(
      "statistics:tab",
      (event) => setStatisticsTab(event.payload),
    );
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, []);
  const sessionsRef = useRef<Session[]>([]);
  sessionsRef.current = snapshot?.sessions ?? [];
  useEffect(() => {
    if (!isTauri()) return;
    const applySession = (id: string) => {
      const session = sessionsRef.current.find((s) => s.id === id);
      setSelectedSession(session ?? ({ id } as Session));
      setStatisticsTab("sessions");
    };
    const pendingSession = getCurrentWebviewWindow().listen<string>(
      "statistics:session",
      (event) => {
        applySession(event.payload);
      },
    );
    const pendingProvider = getCurrentWebviewWindow().listen<{
      provider: string;
      at: number;
    }>("statistics:provider", () => {
      setSelectedSession(null);
      setStatisticsTab("tokens");
    });
    void invoke<{ tab?: string | null; sessionId?: string | null } | null>(
      "take_statistics_target",
    ).then((target) => {
      if (!target) return;
      if (target.sessionId) applySession(target.sessionId);
      else if (target.tab) setStatisticsTab(target.tab);
    });
    return () => {
      void pendingSession.then((unlisten) => unlisten());
      void pendingProvider.then((unlisten) => unlisten());
    };
  }, []);
  // Before the page has anything to draw, its shape in grey.
  const placeholder = (
    <PagePlaceholder theme={themeFor(ink === "light", language)} />
  );
  return (
    <TooltipProvider>
      <div
        ref={setWindowRoot}
        className="statistics-window overlay-scrollbars"
        data-theme={theme}
      >
        <header className="statistics-toolbar" data-tauri-drag-region>
          {ownCaption ? (
            <div className="statistics-toolbar-brand" data-tauri-drag-region>
              <img src={appIcon} alt="" width={18} height={18} />
              <span>Agent HUD</span>
            </div>
          ) : (
            <span
              className="statistics-toolbar-spacer"
              data-tauri-drag-region
            />
          )}
          <Tabs value={statisticsTab} onValueChange={setStatisticsTab}>
            <TabsList>
              <TabsTrigger value="tokens">{t("Usage")}</TabsTrigger>
              <TabsTrigger value="sessions">{t("Sessions")}</TabsTrigger>
            </TabsList>
          </Tabs>
          <div>
            <WindowCaption />
          </div>
        </header>
        {snapshot ? (
          <ViewErrorBoundary onReset={() => setSelectedSession(null)}>
            <Suspense
              fallback={
                statisticsTab === "tokens" ? (
                  <div className="statistics-scroll">{placeholder}</div>
                ) : null
              }
            >
              <div
                ref={setUsageScroller}
                className="statistics-scroll"
                tabIndex={-1}
                style={{
                  display: statisticsTab === "tokens" ? "block" : "none",
                }}
              >
                <Statistics
                  snapshot={snapshot}
                  light={ink === "light"}
                  action={act}
                  active={windowActive && statisticsTab === "tokens"}
                  onSelectSession={(session) => {
                    setSelectedSession(session);
                    setStatisticsTab("sessions");
                  }}
                />
              </div>
              <div
                className="statistics-body"
                style={{
                  display: statisticsTab === "sessions" ? "flex" : "none",
                }}
              >
                <SessionStatistics
                  snapshot={snapshot}
                  light={ink === "light"}
                  action={act}
                  active={windowActive && statisticsTab === "sessions"}
                  initialSessionId={selectedSession?.id ?? null}
                  onClearSelection={() => setSelectedSession(null)}
                />
              </div>
            </Suspense>
          </ViewErrorBoundary>
        ) : !error && statisticsTab === "tokens" ? (
          <div className="statistics-scroll">{placeholder}</div>
        ) : (
          <div className="statistics-scroll">
            <LoadingState
              label={
                error
                  ? t("Couldn’t read local activity")
                  : t("Reading local activity…")
              }
              failed={!!error}
              detail={error}
              retryLabel={t("Retry")}
              onRetry={() => void refresh()}
            />
          </div>
        )}
        <Toaster theme={theme} />
      </div>
    </TooltipProvider>
  );
}
