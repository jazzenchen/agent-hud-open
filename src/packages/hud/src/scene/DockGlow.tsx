import { memo, type ComponentProps } from "react";
import { horizontal, type HUDRect } from "../geometry";
import { HUDGlow } from "../HUDGlow";
import type { GlowAlert } from "../glow-alert";
import type { HUDConfig, HUDEdge, HUDVendor } from "../model";
import { NotchGlow } from "./NotchSurface";
import { usePanelServices } from "../PanelContext";
import { dockSurface, dockTransparency, surfaceGlass } from "./hud-ground";
import type { Rest } from "./rest";
import { DOCKED_FLARE, notchTabRadius, restTransition } from "./rest-style";
import { SIMPLE_EDGE_MARGIN } from "./simple-panel";

/** The scene's glow, with the glow on and not hidden for now (tray, ⌥⌘H):
 * round the notch, or round a Floating dock and what it leaves at its edge. */
export function SceneGlow({
  notch,
  hidden,
  ...dock
}: ComponentProps<typeof DockGlow> & {
  notch: ComponentProps<typeof NotchGlow>["geometry"];
  hidden: boolean;
}) {
  if (!dock.config.glowEnabled || hidden) return null;
  return dock.config.mode === "notch" ? (
    <NotchGlow
      geometry={notch}
      config={dock.config}
      vendors={dock.vendors}
      colors={dock.colors}
      reduceMotion={dock.reduceMotion}
      alert={dock.alert}
    />
  ) : (
    <DockGlow {...dock} />
  );
}

/** A Floating HUD's glow, the notch's own settings: round the dock while it
 * is out, and once it folds, round what it leaves at the edge (the Docked
 * strip, flush with the edge and its shoulders, or the bar). Each is mounted
 * as long as the glow is on and fades in as its shape shows, so no canvas is
 * made again as the dock folds and unfolds (Open #47). */
export const DockGlow = memo(function DockGlow({
  config,
  edge,
  strip,
  metrics,
  rest,
  vendors,
  colors,
  alert,
  showing,
  reduceMotion,
}: {
  config: HUDConfig;
  edge: HUDEdge;
  /** The dock's slot in the scene. */
  strip: HUDRect;
  metrics: { width: number; height: number; radius: number };
  rest?: Rest;
  vendors: HUDVendor[];
  colors: string[];
  alert: GlowAlert | null;
  /** Off while the dock is dragged or a panel or card is out of it. */
  showing: boolean;
  reduceMotion: boolean;
}) {
  const folded = Boolean(rest?.folded);
  // A dock on glass wears no shoulders (HUDMarkStrip), nor does its glow.
  const glass = Boolean(usePanelServices()?.glass);
  const onGlass =
    glass &&
    surfaceGlass(dockSurface(config)).on &&
    dockTransparency(config) > 0;
  const across = horizontal(edge);
  // A Notch out of the notch fills its slot, flush as the notch is.
  const tab = Boolean(config.notchDocked);
  const margin = tab ? 0 : SIMPLE_EDGE_MARGIN;
  // The dock as HUDMarkStrip lays it: its slot, less its margin from the edge.
  const dock: HUDRect = {
    x: strip.x + (edge === "left" ? margin : 0),
    y: strip.y + (edge === "top" ? margin : 0),
    width: metrics.width - (across ? 0 : margin),
    height: metrics.height - (across ? margin : 0),
  };
  const active = vendors.some((vendor) => vendor.working > 0);
  const shared = { config, colors, active, alert, reduceMotion };
  const fade = restTransition(["opacity"], reduceMotion);
  return (
    <>
      <EdgeGlow
        {...shared}
        box={dock}
        edge={edge}
        attached={tab}
        radius={
          tab
            ? notchTabRadius(edge, dock, config.hudSurface?.cornerRadius)
            : metrics.radius
        }
        flare={tab && !onGlass ? DOCKED_FLARE : undefined}
        opacity={showing && !folded ? 1 : 0}
        transition={fade}
      />
      {rest?.style === "logos" && (
        <EdgeGlow
          {...shared}
          box={rest.shape}
          edge={rest.edge}
          attached
          radius={rest.logos.radius}
          flare={onGlass ? 0 : DOCKED_FLARE}
          opacity={showing && folded ? 1 : 0}
          transition={fade}
        />
      )}
      {rest?.style === "bar" && (
        <EdgeGlow
          {...shared}
          box={rest.shape}
          edge={rest.edge}
          // The bar's own shape (RestZone): open on the edge it stands on,
          // round on its other side. One of no thickness still wears its
          // glow, round a hairline.
          attached
          radius={
            Math.max(1, Math.min(rest.shape.width, rest.shape.height)) / 2
          }
          minDepth={1}
          opacity={showing && folded ? 1 : 0}
          transition={fade}
        />
      )}
    </>
  );
});

/** One glow on a box in the scene. The rim's colours run along its length,
 * one per agent in the dock's order, and an attached rim leaves open the side
 * it shares with the screen's edge: it is drawn lying on the top edge and
 * turned or mirrored onto its own, so the agents' colours run as their marks
 * do (left to right, top to bottom). */
function EdgeGlow({
  box,
  edge,
  attached,
  radius,
  flare = 0,
  minDepth = 0,
  opacity,
  transition,
  config,
  colors,
  active,
  alert,
  reduceMotion,
}: {
  box: HUDRect;
  edge: HUDEdge;
  attached: boolean;
  radius: number;
  flare?: number;
  minDepth?: number;
  opacity: number;
  transition?: string;
  config: HUDConfig;
  colors: string[];
  active: boolean;
  alert: GlowAlert | null;
  reduceMotion: boolean;
}) {
  const upright = !horizontal(edge);
  const length = upright ? box.height : box.width;
  const depth = Math.max(minDepth, upright ? box.width : box.height);
  const turn =
    edge === "bottom"
      ? "scaleY(-1)"
      : edge === "right"
        ? "rotate(90deg)"
        : edge === "left"
          ? "scaleX(-1) rotate(90deg)"
          : undefined;
  return (
    <div
      aria-hidden="true"
      className="hud-dock-glow"
      style={{
        position: "absolute",
        left: box.x,
        top: box.y,
        width: box.width,
        height: box.height,
        opacity,
        transition,
        pointerEvents: "none",
        zIndex: 1,
      }}
    >
      <div
        style={{
          position: "absolute",
          left: (box.width - length) / 2,
          top: (box.height - depth) / 2,
          width: length,
          height: depth,
          transform: turn,
        }}
      >
        <HUDGlow
          width={length}
          height={depth}
          attached={attached}
          radius={radius}
          flare={flare}
          outwardOnly={config.glowOutwardOnly}
          style={config.glowStyle}
          effect={config.glowEffect}
          colors={colors}
          active={active}
          period={active ? config.breathSeconds : config.idleBreathSeconds}
          amplitude={config.breathAmplitude}
          brightness={config.glowBrightness}
          range={config.glowRange}
          blur={config.glowBlur}
          pitch={config.glowGridPitch}
          core={config.glowGridCore}
          fade={config.glowGridFade}
          density={config.glowGridDensity}
          reduceMotion={reduceMotion}
          alert={alert}
        />
      </div>
    </div>
  );
}
