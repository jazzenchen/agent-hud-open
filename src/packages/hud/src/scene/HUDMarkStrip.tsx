import { useRef, type CSSProperties, type MutableRefObject } from "react";
import type { DockMemory, Direction } from "../bots/mark-director";
import { horizontal, type HUDRect, type stripMetrics } from "../geometry";
import type { HUDConfig, HUDEdge, HUDVendor } from "../model";
import { Silhouette } from "./NotchSurface";
import { REST_MS, type Rest } from "./rest";
import {
  DOCKED_FLARE,
  dockedShoulders,
  notchTabRadius,
  notchTabStyle,
  restingDockStyle,
  restTransition,
} from "./rest-style";
import type { HUDNativePointer } from "./useHUDInteraction";
import { useT } from "@agent-hud/ui/format-context";
import { AgentMark } from "./AgentMark";
import {
  darkensWithSee,
  dockGround,
  dockTransparency,
  glassFill,
  hudGround,
  panelTransparency,
  surfaceGlass,
} from "./hud-ground";
import { HUDGroundProvider } from "../ground";
import { customSurfaceFill } from "../panel/PanelBackdrop";
import { usePanelServices, type GlassShape } from "../PanelContext";
import { useHUDGlass } from "./useHUDGlass";
import { flushGlassShape } from "./glass-shape";

export function HUDMarkStrip({
  id,
  config,
  edge,
  strip,
  metrics,
  vendors,
  cardVisible,
  light: lights,
  marginStyle,
  dragVisual,
  hovered,
  pointerInside,
  open,
  enclosed,
  sender,
  focusedVendor,
  botDirections,
  dockMemory,
  nativePointer,
  reduceMotion,
  setHovered,
  forceOpen,
  pin,
  rest,
}: {
  id: string;
  config: HUDConfig;
  edge: HUDEdge;
  strip: HUDRect;
  metrics: ReturnType<typeof stripMetrics>;
  vendors: HUDVendor[];
  cardVisible: boolean;
  /** Light or dark: the dock's own, and the open panel's, whose ground the
   * marks sit on while `enclosed`. */
  light: { dock: boolean; panel: boolean };
  marginStyle: CSSProperties;
  dragVisual: boolean;
  hovered: string | null;
  pointerInside: boolean;
  open: boolean;
  /** The full panel is open round the dock, which is then part of it. */
  enclosed?: boolean;
  sender?: { source: string };
  focusedVendor?: HUDVendor;
  botDirections?: Record<string, Direction>;
  dockMemory: MutableRefObject<DockMemory>;
  nativePointer?: HUDNativePointer;
  reduceMotion: boolean;
  setHovered: (key: string | null) => void;
  forceOpen: () => void;
  pin: (key?: string) => void;
  /** How the dock rests, for a dock that folds. */
  rest?: Rest;
}) {
  const t = useT();
  const inPanel = Boolean(enclosed) && config.mode === "simple";
  // Inside the open panel the marks stand on its ground, in its light or
  // dark, which may differ from the dock's own.
  const light = inPanel ? lights.panel : lights.dock;
  const panelSee = panelTransparency(config);
  // A Simple dock stands on its own transparency (hud-ground.ts), and, with
  // Clear glass where the system has glass, on glass once it is still: solid
  // till then. Folded to its logos it keeps its glass, reaching past the edge
  // it is flush with, so the solid ground never stays (where the look turns
  // dark past LIGHT_INK_TURNS_AT, that solid read as a black block).
  const { outline } = dockGround(config, light);
  const services = usePanelServices();
  const see = dockTransparency(config);
  // A Floating dock, and a notch dragged out of the notch, take the HUD's
  // own style, glass and transparency; the notch at the notch stays black.
  const hudSurface = config.mode === "simple" ? config.hudSurface : undefined;
  const dockGlass = surfaceGlass(hudSurface);
  const lay =
    config.mode === "simple" && see > 0 && dockGlass.on
      ? services?.glass
      : undefined;
  const dock = useRef<HTMLDivElement>(null);
  const folded = rest?.folded ?? false;
  const foldedLogos = folded && rest?.style === "logos";
  // A Notch out of the notch rounds only its side away from the edge.
  const corner = hudSurface?.cornerRadius;
  const place = `${edge} ${strip.x} ${strip.y} ${metrics.width} ${metrics.height} ${metrics.radius} ${corner} ${vendors.length}`;
  // Where the dock's glass lay when it was last out and still, for it to
  // grow back there as the dock unfolds.
  const unfolded = useRef<{ place: string; shape: GlassShape } | null>(null);
  const glassed = useHUDGlass({
    name: "dock",
    lay,
    active: !folded || foldedLogos,
    // Glass cannot follow a drag: hidden then, the dock never solid.
    veiled: inPanel || dragVisual,
    settleKey: `${place} ${folded}`,
    // The glass folds and unfolds with the dock, on its CSS transition.
    tween: reduceMotion ? 0 : REST_MS / 1000,
    target: () => {
      if (foldedLogos && rest) {
        const scene = dock.current
          ?.closest(".hud-scene")
          ?.getBoundingClientRect();
        if (!scene) return null;
        return flushGlassShape(
          {
            left: scene.left + rest.shape.x,
            top: scene.top + rest.shape.y,
            width: rest.shape.width,
            height: rest.shape.height,
          },
          rest.edge,
          rest.logos.radius,
        );
      }
      const last = unfolded.current;
      return !folded && last?.place === place ? last.shape : null;
    },
    settled: (shape) => {
      if (!folded) unfolded.current = { place, shape };
    },
    dark: !light,
    clear: dockGlass.style === "clear",
    measure: () => {
      const box = dock.current?.getBoundingClientRect();
      if (!box || box.width < 1 || box.height < 1) return null;
      if (foldedLogos && rest)
        return flushGlassShape(box, rest.edge, rest.logos.radius);
      // A Notch out of the notch is flush with its edge, as the notch is.
      if (config.notchDocked)
        return flushGlassShape(
          box,
          edge,
          notchTabRadius(edge, metrics, corner),
        );
      return {
        x: box.left,
        y: box.top,
        width: box.width,
        height: box.height,
        radius: metrics.radius,
      };
    },
  });
  const dockDarkens = darkensWithSee({
    clearGlass: dockGlass.on,
    glassStyle: dockGlass.style,
  });
  // Held or inside the panel its glass is only hidden: never solid.
  const baseFill = glassFill(
    light,
    see,
    Boolean(lay),
    glassed || dragVisual || inPanel,
    dockDarkens,
  );
  const dockAlpha = lay && !(glassed || dragVisual || inPanel) ? 1 : 1 - see;
  const fill = customSurfaceFill(hudSurface, dockAlpha) ?? baseFill;
  // New corners (the look's cornerRadius, or a new Size) ease in, beside
  // whatever the dock's rest moves.
  const restStyle = restingDockStyle(rest);
  const dockTransition =
    [
      restStyle.transition,
      restStyle.transition?.includes("border-radius")
        ? undefined
        : restTransition(["border-radius"], reduceMotion),
    ]
      .filter(Boolean)
      .join(", ") || undefined;

  return (
    <HUDGroundProvider look={{ solidTransparency: inPanel ? panelSee : see }}>
      {config.mode === "notch" ? (
        <div
          className="hud-classic-silhouette"
          aria-label={t("Hover to expand Agent HUD")}
          tabIndex={-1}
          role="button"
          aria-describedby={`hud-instructions-${id}`}
          onFocus={(event) => event.currentTarget.blur()}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") forceOpen();
          }}
          style={{
            position: "absolute",
            left: -8,
            top: 0,
            width: strip.width + 16,
            height: strip.height,
            cursor: dragVisual ? "grabbing" : "default",
          }}
        >
          {config.hasNotch && cardVisible && light && (
            <Silhouette
              width={strip.width + 16}
              height={strip.height}
              edge="top"
              flare={8}
              radius={metrics.radius}
              fill="#000"
              outline={outline}
            />
          )}
        </div>
      ) : (
        <div
          ref={dock}
          className="hud-mark-strip"
          style={{
            position: "relative",
            display: "flex",
            flexDirection: horizontal(edge) ? "row" : "column",
            alignItems: horizontal(edge) ? "center" : "flex-start",
            justifyContent: "flex-start",
            gap: metrics.gap,
            ...(config.mode === "simple"
              ? {
                  ...marginStyle,
                  width: metrics.width - (horizontal(edge) ? 0 : 3),
                  height: metrics.height - (horizontal(edge) ? 3 : 0),
                  paddingTop: metrics.padding.top,
                  paddingRight: metrics.padding.right,
                  paddingBottom: metrics.padding.bottom,
                  paddingLeft: metrics.padding.left,
                  borderRadius: metrics.radius,
                  // The dock keeps its own ground while a card is open,
                  // which is cut where the dock is; the full panel takes it
                  // in, and the panel's ground is the dock's.
                  background: inPanel ? "transparent" : fill,
                  border: 0,
                  boxShadow: inPanel ? "none" : `inset 0 0 0 1px ${outline}`,
                  backdropFilter: undefined,
                  ...(config.notchDocked
                    ? notchTabStyle(edge, metrics, corner)
                    : {}),
                  ...restStyle,
                  transition: dockTransition,
                }
              : {
                  width: strip.width,
                  height: strip.height,
                  alignItems: "center",
                  justifyContent: "center",
                }),
          }}
        >
          {(config.notchDocked && !config.notchLogos ? [] : vendors).map(
            (vendor, index) => (
              <div
                key={vendor.key}
                style={{
                  position: "relative",
                  zIndex: 1,
                  display: "flex",
                  flex: "none",
                }}
              >
                <AgentMark
                  ground={
                    config.mode !== "simple"
                      ? undefined
                      : inPanel
                        ? (customSurfaceFill(
                            config.panelSurface,
                            1 - panelSee,
                          ) ??
                          hudGround(
                            light,
                            1 - panelSee,
                            darkensWithSee({
                              clearGlass: surfaceGlass(config.panelSurface).on,
                              glassStyle: surfaceGlass(config.panelSurface)
                                .style,
                            }),
                          ).fill)
                        : fill
                  }
                  vendor={vendor}
                  index={index}
                  config={config}
                  edge={edge}
                  strip={strip}
                  metrics={metrics}
                  light={light}
                  dragVisual={dragVisual}
                  hovered={hovered}
                  pointerInside={pointerInside}
                  open={open}
                  sender={sender}
                  focusedVendor={focusedVendor}
                  botDirections={botDirections}
                  dockMemory={dockMemory}
                  nativePointer={nativePointer}
                  reduceMotion={reduceMotion}
                  setHovered={setHovered}
                  pin={pin}
                  compact={rest?.style === "logos" ? rest.folded : undefined}
                />
              </div>
            ),
          )}
          {config.mode === "simple" &&
            // On glass, which is only ever a rounded box, the dock wears no
            // shoulders: they would be its tint over nothing.
            !lay &&
            !inPanel &&
            (rest?.style === "logos" || config.notchDocked) &&
            dockedShoulders(edge, DOCKED_FLARE, fill).map((style, at) => (
              <span
                key={at}
                aria-hidden="true"
                style={{
                  ...style,
                  opacity: config.notchDocked || rest?.folded ? 1 : 0,
                  transition: restTransition(["opacity"], reduceMotion),
                }}
              />
            ))}
        </div>
      )}
    </HUDGroundProvider>
  );
}
