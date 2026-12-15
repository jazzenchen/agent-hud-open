/* A persistent macOS Desktop Widget created from any HUD panel: lives on the
 * desktop wallpaper layer (or toggled floating), renders live Agent HUD data
 * with its saved layout and panelSurface, and restores cleanly to any screen's
 * HUD in one click. */
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { GripHorizontal, Layers, Pin, RotateCcw, X } from "lucide-react";
import type { DesktopWidget } from "@agent-hud/protocol";
import { FormatProvider, useT } from "@agent-hud/ui/format-context";
import { snapshotLanguage } from "@agent-hud/ui/format";
import {
  PanelServicesProvider,
  type PanelServices,
} from "@agent-hud/hud/PanelContext";
import {
  PanelBackdrop,
  customSurfaceFill,
  resolveSurfaceAppearance,
} from "@agent-hud/hud/PanelBackdrop";
import { SourceHoverPanel } from "@agent-hud/hud/HoverPanel";
import { HUDLogo } from "@agent-hud/hud/HUDScene";
import { HUDGroundProvider } from "@agent-hud/hud/ground";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import { useHUD } from "./lib/use-hud";
import { presentationRequest, useHUDConfig } from "./lib/use-hud-config";
import { useHUDGeometry } from "./lib/use-hud-geometry";
import { storageKeys } from "./lib/storage-keys";

function WidgetBody({
  widget,
  monitors,
  snapshot,
}: {
  widget: DesktopWidget;
  monitors: ReturnType<typeof useHUDGeometry>["monitors"];
  snapshot: NonNullable<ReturnType<typeof useHUD>["snapshot"]>;
}) {
  const t = useT();
  const root = useRef<HTMLDivElement>(null);
  const [hovered, setHovered] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [restoredMsg, setRestoredMsg] = useState<string | null>(null);
  const [systemLight, setSystemLight] = useState(
    () => matchMedia("(prefers-color-scheme: light)").matches,
  );
  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: light)");
    const onChange = () => setSystemLight(media.matches);
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);

  // Auto-size native window height to panel content.
  useEffect(() => {
    const el = root.current;
    if (!el || !isTauri()) return;
    let raf = 0;
    const sync = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const height = Math.min(
          1400,
          Math.max(100, Math.ceil(el.scrollHeight)),
        );
        void invoke("widget_resize", {
          id: widget.id,
          width: widget.width || 520,
          height,
        });
      });
    };
    sync();
    const observer = new ResizeObserver(sync);
    observer.observe(el);
    return () => {
      cancelAnimationFrame(raf);
      observer.disconnect();
    };
  }, [widget.id, widget.width]);

  // Persist dragged position on the desktop.
  useEffect(() => {
    if (!isTauri()) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const win = getCurrentWindow();
    const listen = win.onMoved(({ payload }) => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        // The window's own scale, not the page's: a widget dragged onto a
        // screen of another scale is measured there.
        void win.scaleFactor().then((scale) => {
          const at = payload.toLogical(scale);
          void presentationRequest("update_widget", {
            id: widget.id,
            x: Math.round(at.x),
            y: Math.round(at.y),
          });
        });
      }, 280);
    });
    return () => {
      clearTimeout(timer);
      void listen.then((unlisten) => unlisten());
    };
  }, [widget.id]);

  const panelSurface = widget.panelSurface ?? {};
  const transparency =
    typeof panelSurface.transparency === "number"
      ? panelSurface.transparency
      : 0;
  const appAppearance = snapshot.settings.appearance ?? "dark";
  const { light } = resolveSurfaceAppearance(
    panelSurface.appearance,
    appAppearance,
    systemLight,
  );
  const hidden = new Set(widget.layout.hiddenSections ?? []);
  const config: HUDConfig = {
    ...defaultHUDConfig,
    appearance: light ? "light" : "dark",
    animations: snapshot.settings.animations,
    solidTransparency: transparency,
    panelSurface,
    panelLayout: widget.layout,
    panelWidth: widget.width || widget.layout.style?.width || 520,
    sessionList: !hidden.has("sessions"),
    quotaDetails: !hidden.has("blocks"),
    tokenUsage: !hidden.has("tokens"),
    resetCountdown: widget.layout.countdown ?? true,
    panelOrder: widget.layout.order ?? [],
    panelSections: [
      ...new Set([
        ...(widget.layout.sections ?? []),
        ...defaultHUDConfig.panelSections,
      ]),
    ] as HUDConfig["panelSections"],
    layoutDensity:
      widget.layout.style?.spacing === "compact"
        ? "compact"
        : widget.layout.style?.spacing === "roomy"
          ? "comfortable"
          : "normal",
  };
  const alpha = Math.max(0.05, 1 - transparency);
  const background =
    customSurfaceFill(panelSurface, alpha) ??
    (light ? `rgba(245,245,247,${alpha})` : `rgba(20,20,24,${alpha})`);
  const isFloating = widget.layer === "floating";

  const restoreTo = (targetScreen: string, label: string) => {
    setMenuOpen(false);
    void presentationRequest("restore_widget", {
      id: widget.id,
      targetScreen,
    }).then(() => {
      setRestoredMsg(label);
      setTimeout(() => setRestoredMsg(null), 2200);
    });
  };

  const toggleLayer = () => {
    void presentationRequest("update_widget", {
      id: widget.id,
      layer: isFloating ? "desktop" : "floating",
    });
  };

  const remove = () => {
    void presentationRequest("delete_widget", { id: widget.id });
  };

  const pillBtn = {
    display: "inline-flex",
    alignItems: "center",
    gap: 4,
    height: 22,
    padding: "0 8px",
    borderRadius: 999,
    border: `1px solid ${light ? "rgba(0,0,0,0.12)" : "rgba(255,255,255,0.14)"}`,
    background: light ? "rgba(255,255,255,0.82)" : "rgba(18,18,22,0.82)",
    color: light ? "#1c1c1e" : "#f2f2f7",
    fontSize: 11,
    fontWeight: 500,
    cursor: "pointer",
    backdropFilter: "blur(10px)",
  } as const;

  return (
    <div
      ref={root}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => {
        setHovered(false);
        setMenuOpen(false);
      }}
      style={{
        position: "relative",
        width: config.panelWidth,
        background,
        borderRadius: 24,
        overflow: "hidden",
        border: `1px solid ${light ? "rgba(0,0,0,0.10)" : "rgba(255,255,255,0.10)"}`,
        colorScheme: light ? "light" : "dark",
      }}
    >
      <PanelBackdrop style={panelSurface} />
      {/* Subtle hover bar: drag region + Desktop/Floating toggle + Restore to HUD + Remove */}
      <div
        data-tauri-drag-region
        style={{
          position: "absolute",
          top: 6,
          left: 10,
          right: 10,
          zIndex: 20,
          display: "flex",
          alignItems: "center",
          gap: 6,
          opacity: hovered || menuOpen || restoredMsg ? 1 : 0,
          transition: "opacity 160ms ease",
          pointerEvents: hovered || menuOpen || restoredMsg ? "auto" : "none",
        }}
      >
        <div
          data-tauri-drag-region
          title={t("Drag widget")}
          style={{
            ...pillBtn,
            cursor: "grab",
            padding: "0 7px",
          }}
        >
          <GripHorizontal size={12} />
        </div>
        <div data-tauri-drag-region style={{ flex: 1, height: 22 }} />
        {restoredMsg && (
          <span
            style={{
              ...pillBtn,
              cursor: "default",
              color: light ? "#15803d" : "#4ade80",
            }}
          >
            {t("Restored")}: {restoredMsg}
          </span>
        )}
        <button
          type="button"
          onClick={toggleLayer}
          title={
            isFloating
              ? t("Pinned above windows — click to place on desktop")
              : t("On desktop layer — click to float above windows")
          }
          style={pillBtn}
        >
          {isFloating ? <Pin size={11} /> : <Layers size={11} />}
          <span>{isFloating ? t("Floating") : t("Desktop")}</span>
        </button>
        <div style={{ position: "relative" }}>
          <button
            type="button"
            onClick={() => setMenuOpen((v) => !v)}
            title={t("Restore this panel to a screen's HUD")}
            style={pillBtn}
          >
            <RotateCcw size={11} />
            <span>{t("Restore to HUD")}</span>
          </button>
          {menuOpen && (
            <div
              style={{
                position: "absolute",
                top: 26,
                right: 0,
                minWidth: 180,
                padding: 4,
                borderRadius: 10,
                border: `1px solid ${light ? "rgba(0,0,0,0.12)" : "rgba(255,255,255,0.16)"}`,
                background: light
                  ? "rgba(250,250,252,0.96)"
                  : "rgba(22,22,26,0.96)",
                boxShadow: "0 8px 24px rgba(0,0,0,0.35)",
                display: "flex",
                flexDirection: "column",
                gap: 2,
                zIndex: 30,
              }}
            >
              <button
                type="button"
                onClick={() => restoreTo("all", t("All screens"))}
                style={{
                  textAlign: "left",
                  border: 0,
                  background: "transparent",
                  color: light ? "#1c1c1e" : "#f2f2f7",
                  fontSize: 11,
                  padding: "6px 8px",
                  borderRadius: 6,
                  cursor: "pointer",
                }}
              >
                {t("All screens (Default)")}
              </button>
              {monitors.map((m) => {
                const label = m.name || `Screen ${m.index + 1}`;
                return (
                  <button
                    key={m.screenId}
                    type="button"
                    onClick={() => restoreTo(m.screenId, label)}
                    style={{
                      textAlign: "left",
                      border: 0,
                      background: "transparent",
                      color: light ? "#1c1c1e" : "#f2f2f7",
                      fontSize: 11,
                      padding: "6px 8px",
                      borderRadius: 6,
                      cursor: "pointer",
                    }}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          )}
        </div>
        <button
          type="button"
          onClick={remove}
          aria-label={t("Remove widget")}
          title={t("Remove widget")}
          style={{ ...pillBtn, padding: "0 6px" }}
        >
          <X size={12} />
        </button>
      </div>
      <div
        style={{
          position: "relative",
          zIndex: 1,
          padding: widget.layout.style?.separators !== false ? 10 : 18,
        }}
      >
        <HUDGroundProvider look={{ solidTransparency: transparency }}>
          <SourceHoverPanel
            config={config}
            snapshot={snapshot}
            light={light}
            Logo={HUDLogo}
            active={true}
            onConfigure={() => {
              if (isTauri()) void invoke("hud_show_main", { page: "panel" });
            }}
            onStats={() => {
              if (isTauri()) void invoke("open_statistics", {});
            }}
          />
        </HUDGroundProvider>
      </div>
    </div>
  );
}

export default function HUDWidget() {
  const widgetId = new URLSearchParams(location.search).get("widgetId") ?? "";
  const { snapshot, act, refresh } = useHUD({ active: true });
  const { monitors } = useHUDGeometry(undefined, true);
  const screenContexts = useMemo(
    () =>
      monitors.map((m) => ({
        id: m.screenId,
        monitorIndex: m.index,
        hasNotch: m.notch !== null,
      })),
    [monitors],
  );
  const { presentation } = useHUDConfig("all", screenContexts, true);
  const widget = presentation?.widgets?.find((w) => w.id === widgetId) ?? null;

  const services = useMemo<PanelServices>(
    () => ({
      query: (method, params) => act(method, params),
      readImage: (src) =>
        isTauri()
          ? invoke<string>("hud_read_image", { path: src })
          : Promise.resolve(src),
      refresh: () => refresh(),
      openSession: async (session) => {
        try {
          await act("open_session", { id: session.id });
          return true;
        } catch {
          return false;
        }
      },
      openSettingsPage: (page) => {
        if (isTauri()) void invoke("hud_show_main", { page });
      },
      selectSession: (session) => {
        if (isTauri())
          void invoke("open_statistics", { sessionId: session.id });
      },
      selectProvider: (provider) => {
        const payload = { provider, at: Date.now() };
        localStorage.setItem(
          storageKeys.highlightProvider,
          JSON.stringify(payload),
        );
        if (isTauri()) void emit("statistics:provider", payload);
      },
    }),
    [act, refresh],
  );

  if (!snapshot || !widget) return null;
  return (
    <FormatProvider
      setting={snapshotLanguage(snapshot)}
      quotaDisplay={snapshot.settings.quotaDisplay}
    >
      {/* The provider wraps the whole widget: its backdrop reads a file
          image through `readImage` too, not only the panel. */}
      <PanelServicesProvider value={services}>
        <WidgetBody widget={widget} monitors={monitors} snapshot={snapshot} />
      </PanelServicesProvider>
    </FormatProvider>
  );
}
