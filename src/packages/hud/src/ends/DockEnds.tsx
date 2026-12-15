import { useEffect, type RefObject } from "react";
import { AnimatePresence } from "motion/react";
import type { HUDRect } from "../geometry";
import type { HUDConfig, HUDEdge } from "../model";
import type { HUDNativePointer } from "../scene/useHUDInteraction";
import { END_SIDES, type DockEndsGeometry, type EndSide } from "./end-geometry";
import { EndFlights } from "./EndFlights";
import { EndPill } from "./EndPill";
import type { DockEndsState } from "./useDockEnds";
import type { EndFade } from "./useParkedEnds";
import { HUDGroundProvider } from "../ground";
import {
  dockGround,
  dockSurface,
  dockTransparency,
  surfaceGlass,
} from "../scene/hud-ground";
import { usePanelServices } from "../PanelContext";

const inside = (rect: HUDRect, point: { x: number; y: number }, pad = 0) =>
  point.x >= rect.x - pad &&
  point.x <= rect.x + rect.width + pad &&
  point.y >= rect.y - pad &&
  point.y <= rect.y + rect.height + pad;

/** The dock's ends, the cards flying to them, and which end the pointer is
 * on: it stays the one whose panel shows until the pointer reaches the dock
 * or the HUD closes. The clipboard's end has its own countdown and shows how
 * many wait in its draft. */
export function DockEnds({
  ends,
  geometry,
  counts,
  fade,
  clip,
  config,
  edge,
  strip,
  frame,
  cardVisible,
  showing,
  dragging,
  light,
  reduceMotion,
  nativePointer,
  scene,
  collapsed,
  pointerInside,
  entered,
  domExited,
  forceOpen,
}: {
  ends: DockEndsState;
  geometry: DockEndsGeometry;
  counts: Record<EndSide, number>;
  fade: EndFade;
  clip: { fade: EndFade; count: number };
  config: HUDConfig;
  edge: HUDEdge;
  strip: HUDRect;
  frame: HUDRect;
  cardVisible: boolean;
  /** An end's panel is on show. */
  showing: boolean;
  dragging: boolean;
  light: boolean;
  reduceMotion: boolean;
  nativePointer?: HUDNativePointer;
  scene: RefObject<HTMLElement | null>;
  collapsed: boolean;
  pointerInside: boolean;
  entered: (optionDown?: boolean) => void;
  domExited: (event?: { relatedTarget?: EventTarget | null }) => void;
  forceOpen: () => void;
}) {
  const notch = config.mode === "notch";
  // The notch becomes the card: its ends wait in its row till it is back.
  const hidden = dragging || (notch && cardVisible);
  const { setHovered } = ends;
  useEffect(() => {
    ends.cardFrame.current = cardVisible && !showing ? frame : null;
  });
  // On the dock itself the dock's own panel takes over.
  const onDock = (point: { x: number; y: number }) =>
    inside(strip, point) && !(notch && cardVisible);
  useEffect(() => {
    const point = nativePointer?.point;
    if (!nativePointer?.inside || !point) return;
    const side = END_SIDES.find(
      (s) => !hidden && counts[s] > 0 && inside(geometry[s], point, 3),
    );
    if (side) setHovered(side);
    else if (onDock(point)) setHovered(null);
  }, [nativePointer]);
  useEffect(() => {
    const element = scene.current;
    if (nativePointer || !element) return;
    const over = (event: PointerEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      const end = target?.closest<HTMLElement>(".hud-dock-end")?.dataset.end;
      const side = END_SIDES.find((name) => name === end);
      if (side) setHovered(side);
      else if (target?.closest(".hud-resting-strip") && !(notch && cardVisible))
        setHovered(null);
    };
    element.addEventListener("pointerover", over);
    return () => element.removeEventListener("pointerover", over);
  }, [Boolean(nativePointer), notch, cardVisible]);
  useEffect(() => {
    if (collapsed && !pointerInside) setHovered(null);
  }, [collapsed, pointerInside]);

  const rowDark = notch && config.hasNotch;
  // Beside a notch whose bubbles don't merge, each end is a bubble of its
  // own, as black as the notch it stands by.
  const apart = notch && !config.mergesBubbles;
  // The ends stand on the dock's ground and read their greys from it; on a
  // Simple dock with Clear glass each end has glass of its own behind it,
  // once still.
  const ground = dockGround(config, rowDark && apart ? false : light);
  const fill = rowDark && apart ? "#000" : ground.fill;
  const { outline } = ground;
  const services = usePanelServices();
  const see = dockTransparency(config);
  const glass = surfaceGlass(dockSurface(config));
  const lay =
    config.mode === "simple" && see > 0 && glass.on
      ? services?.glass
      : undefined;
  return (
    <HUDGroundProvider look={{ solidTransparency: dockTransparency(config) }}>
      <AnimatePresence>
        {!hidden &&
          END_SIDES.filter((side) => counts[side] > 0).map((side) => (
            <EndPill
              key={side}
              side={side}
              rect={geometry[side]}
              count={side === "clip" ? clip.count : counts[side]}
              grounded={config.mode === "simple" || apart}
              light={rowDark ? false : light}
              fill={fill}
              outline={outline}
              glass={lay}
              transparency={see}
              clearGlass={glass.style === "clear"}
              fade={side === "clip" ? clip.fade : fade}
              reduceMotion={reduceMotion}
              onEnter={(altKey) => {
                if (nativePointer) return;
                setHovered(side);
                entered(altKey);
              }}
              onLeave={domExited}
              onPick={() => {
                setHovered(side);
                forceOpen();
              }}
            />
          ))}
      </AnimatePresence>
      <EndFlights
        flights={ends.flights}
        rects={geometry}
        edge={edge}
        ground={rowDark ? "#000" : fill}
        outline={outline}
        light={rowDark ? false : light}
        land={ends.land}
      />
    </HUDGroundProvider>
  );
}
