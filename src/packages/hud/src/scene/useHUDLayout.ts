import { useState, type CSSProperties } from "react";
import type { Approval, IslandEvent, Snapshot } from "@agent-hud/protocol";
import { compactAlertDockWidth } from "../alerts/CompactAlertView";
import { dockEnds, endAnchor, type EndSide } from "../ends/end-geometry";
import {
  horizontal,
  panelCornerRadius,
  type HUDRect,
  type StripMetrics,
} from "../geometry";
import { cardRect, dragSurfaceGeometry, parkedRect } from "../placement";
import {
  HUD_METRICS,
  vendorKey,
  type HUDConfig,
  type HUDEdge,
  type HUDVendor,
} from "../model";
import { peekLineWidth } from "./AgentPeek";
import { SIMPLE_EDGE_MARGIN, surfaceBorder } from "./simple-panel";
import { useNotchGeometry } from "./NotchSurface";
import { useRequestDelivery } from "./request-delivery";
import { snapshotLanguage } from "@agent-hud/ui/format";
import {
  HUD_FONT,
  dockTransparency,
  hudLook,
  panelTransparency,
} from "./hud-ground";
export { HUD_FONT, hudGround } from "./hud-ground";

export interface UseHUDLayoutArgs {
  config: HUDConfig;
  snapshot: Snapshot;
  vendors: HUDVendor[];
  metrics: StripMetrics;
  screen: { width: number; height: number };
  notchFrame?: HUDRect;
  /** The measuring copy's height for the panel, padding included. */
  contentHeight: number;
  systemLight: boolean;
  open: boolean;
  pinned: boolean;
  dragging: boolean;
  reduceMotion: boolean;
  hovered: string | null;
  request?: Approval;
  event?: IslandEvent;
  inUsagePanel?: boolean;
  requestsCount: number;
  /** The end whose panel shows, and how many each end shows. */
  ends: { view: EndSide | null; counts: Record<EndSide, number> };
}

export function useHUDLayout({
  config,
  snapshot,
  vendors,
  metrics,
  screen,
  notchFrame,
  contentHeight,
  systemLight,
  open,
  pinned,
  dragging,
  reduceMotion,
  hovered,
  request,
  event,
  inUsagePanel = false,
  requestsCount,
  ends,
}: UseHUDLayoutArgs) {
  const edge: HUDEdge = config.mode === "notch" ? "top" : config.edge;
  const strip =
    config.mode === "notch" && notchFrame
      ? notchFrame
      : parkedRect(screen, metrics, config);
  const grab = dragSurfaceGeometry(strip, config, metrics.radius, screen);
  const endRects = dockEnds(strip, edge, config, metrics, screen, ends.counts);
  // A card an end opens comes out of that end, not out of its agent's mark.
  const fromEnd = ends.view ? endRects[ends.view] : undefined;
  const { light, dockLight, fill, outline, shadow } = hudLook(
    config,
    systemLight,
  );

  // The agent the card is for: the sender of the event on show, otherwise the hovered mark. A dock never gives
  // its marks up to an event, so hovering another mark does not move an event's card (ScreenHUD.focus).
  const sender = fromEnd ? undefined : (request ?? event);
  const standaloneAlert = Boolean(request || (event && !inUsagePanel));
  const focusedVendor = fromEnd
    ? undefined
    : sender && config.mode !== "notch" && !inUsagePanel
      ? vendors.find((v) => v.key === vendorKey(sender.source))
      : config.separatesAgents && config.mode !== "notch"
        ? vendors.find((v) => v.key === hovered)
        : undefined;

  const delivery = useRequestDelivery(snapshot, request, focusedVendor?.key);

  // The inspector and the messages not delivered, like a message, are a card
  // of their own beside the dock; only the notch grows it out of itself.
  const endPanel = ends.view === "clip" || ends.view === "held";
  const detached =
    config.mode !== "notch" &&
    Boolean(focusedVendor || standaloneAlert || endPanel);
  const peek = Boolean(
    open && detached && !pinned && !standaloneAlert && focusedVendor,
  );
  const scale = Math.max(
    1,
    (config.mode === "simple" ? config.simpleSize : 26) / 26,
  );
  const simplePeek = Boolean(peek && config.mode === "simple");
  const surfaceFlare = open
    ? HUD_METRICS.expandedFlare
    : HUD_METRICS.collapsedFlare;
  const flared = !detached && config.mode !== "simple";
  // An end's own panel keeps narrow; out of the notch it is a card beside
  // the dock, at any edge.
  // The frame's outline, inside its width and height (border-box).
  const border = surfaceBorder(config.mode, detached, simplePeek);
  // The panel takes the width its layout asks (an agent's may be any), at
  // most as wide as its screen.
  const onScreen = (width: number) => Math.min(screen.width - 16, width);
  const fullWidth = endPanel
    ? (ends.view === "held" ? 440 : 380) +
      (detached || horizontal(edge) ? 0 : metrics.width + 12)
    : standaloneAlert
      ? 470
      : focusedVendor
        ? Math.max(440, config.panelWidth - 100)
        : !horizontal(edge) && !detached
          ? // On a side edge the panel holds the dock beside its content:
            // never narrower than the dock needs.
            onScreen(
              Math.max(
                config.panelWidth,
                metrics.width + 12 + surfaceFlare + 16 + 1,
              ),
            )
          : onScreen(config.panelWidth);
  // On a side edge the line starts behind the dock, so it reads as the dock growing; that side carries no text.
  const peekTuck =
    simplePeek && !horizontal(edge) ? Math.round(strip.width / 2) : 0;
  const peekWidth =
    simplePeek && focusedVendor
      ? peekLineWidth(
          focusedVendor,
          scale,
          snapshotLanguage(snapshot),
          peekTuck,
          snapshot.settings.quotaDisplay,
        )
      : 196 * scale;
  // Cards carry their own padding, so the panel around them keeps less.
  const carded = config.panelLayout.style?.separators !== false;
  const side = carded ? 10 : 18;
  const end = carded ? 10 : 14;
  const bodyPadding = detached
    ? { top: end, right: side, bottom: end, left: side }
    : config.mode === "notch"
      ? {
          // Below a hardware notch's row, whatever the look: the row is as
          // tall as the notch, and a see-through ground shows the first cards
          // reaching into it.
          top: config.hasNotch
            ? Math.max(32 + (light ? 14 : 0), Math.ceil(config.notchHeight) + 8)
            : 32,
          right: side,
          bottom: end,
          left: side,
        }
      : {
          top: edge === "top" ? metrics.height + 12 : end,
          right: edge === "right" ? metrics.width + 12 : side,
          bottom: edge === "bottom" ? metrics.height + 12 : end,
          left: edge === "left" ? metrics.width + 12 : side,
        };
  // The natural height of the panel's body on show, once it has its final
  // width (useShownHeight): it wins over the copy's.
  const [shownBodyHeight, onBodyHeight] = useState<number | null>(null);
  // The panel's height, padding included: the copy's as it opens, then what it shows.
  const panelHeight =
    shownBodyHeight === null
      ? contentHeight
      : Math.ceil(shownBodyHeight + bodyPadding.top + bodyPadding.bottom);
  const targetSize =
    !open && (request || event)
      ? {
          width:
            config.mode === "notch"
              ? config.notchWidth + 256
              : Math.min(
                  compactAlertDockWidth(
                    request,
                    event,
                    requestsCount,
                    scale,
                    snapshotLanguage(snapshot),
                  ),
                  screen.width,
                ),
          height:
            config.mode === "notch"
              ? Math.max(38, config.notchHeight)
              : 26 * scale,
        }
      : peek && focusedVendor
        ? {
            width: peekWidth,
            height: simplePeek
              ? 26 * scale
              : (20 +
                  (1 +
                    focusedVendor.quotas.length +
                    (focusedVendor.balance ? 1 : 0)) *
                    18) *
                scale,
          }
        : {
            width: fullWidth,
            height: Math.max(
              80,
              Math.min(panelHeight + 2 * border, screen.height - 80),
            ),
          };

  const focusedIndex = vendors.findIndex((v) => v.key === focusedVendor?.key);
  // ScreenHUD.eventMark: when an alert's vendor isn't on the dock strip, anchor to the middle of the strip.
  const anchor = fromEnd
    ? endAnchor(fromEnd, edge)
    : focusedIndex >= 0
      ? (horizontal(edge) ? strip.x : strip.y) + metrics.centers[focusedIndex]
      : sender && config.mode !== "notch" && !inUsagePanel
        ? horizontal(edge)
          ? strip.x + strip.width / 2
          : strip.y + strip.height / 2
        : undefined;
  const placed = cardRect(
    screen,
    strip,
    edge,
    targetSize,
    detached || Boolean(config.floatingPosition),
    anchor,
    simplePeek && !horizontal(edge) ? -strip.width / 2 : 6,
  );
  const frame = config.floatingPosition
    ? {
        ...placed,
        x: Math.max(0, Math.min(placed.x, screen.width - placed.width)),
        y: Math.max(0, Math.min(placed.y, screen.height - placed.height)),
      }
    : config.mode === "notch"
      ? {
          ...placed,
          x: placed.x - surfaceFlare,
          width: placed.width + surfaceFlare * 2,
        }
      : placed;
  const cardVisible = !dragging && (open || Boolean(request || event));
  // The notch grows sideways for the ends that show.
  const { head: headWing, tail: tailWing } = endRects.wings;
  const collapsedCanvas = {
    ...strip,
    x: strip.x - 8 - headWing,
    width: strip.width + 16 + headWing + tailWing,
  };
  const notchTarget = cardVisible ? frame : collapsedCanvas;
  const notchRadius = cardVisible
    ? open
      ? panelCornerRadius(config)
      : Math.max(metrics.radius, 14)
    : metrics.radius;
  const notchGeometry = useNotchGeometry(
    notchTarget,
    cardVisible ? surfaceFlare : 8,
    notchRadius,
    reduceMotion || dragging,
  );

  const surfacePadding = {
    top: bodyPadding.top + (flared && !horizontal(edge) ? surfaceFlare : 0),
    right: bodyPadding.right + (flared && horizontal(edge) ? surfaceFlare : 0),
    bottom:
      bodyPadding.bottom + (flared && !horizontal(edge) ? surfaceFlare : 0),
    left: bodyPadding.left + (flared && horizontal(edge) ? surfaceFlare : 0),
  };
  const marginStyle: CSSProperties =
    config.mode !== "simple"
      ? {}
      : edge === "top"
        ? { marginTop: SIMPLE_EDGE_MARGIN }
        : edge === "bottom"
          ? { marginBottom: SIMPLE_EDGE_MARGIN }
          : edge === "left"
            ? { marginLeft: SIMPLE_EDGE_MARGIN }
            : { marginRight: SIMPLE_EDGE_MARGIN };
  // The body's own width: the frame's, less its outline on both sides.
  const measurementWidth = Math.max(
    1,
    Math.min(fullWidth, screen.width) - 2 * border,
  );
  // What the panel's body may take of the frame; the rest scrolls.
  const bodyMaxHeight = Math.max(
    40,
    frame.height - surfacePadding.top - surfacePadding.bottom,
  );

  const sceneStyle: CSSProperties = {
    position: "relative",
    height: screen.height,
    width: "100%",
    overflow: "hidden",
    isolation: "isolate",
    fontFamily: HUD_FONT,
    color: light ? "#1c1c1e" : "#f2f2f7",
  };
  return {
    edge,
    strip,
    endRects,
    grab,
    light,
    dockLight,
    panelGround: { solidTransparency: panelTransparency(config) },
    dockGround: { solidTransparency: dockTransparency(config) },
    sceneStyle,
    fill,
    outline,
    shadow,
    sender,
    focusedVendor,
    delivery,
    detached,
    peek,
    scale,
    simplePeek,
    peekTuck,
    targetSize,
    surfaceFlare,
    flared,
    frame,
    cardVisible,
    notchTarget,
    notchGeometry,
    bodyPadding,
    surfacePadding,
    marginStyle,
    measurementWidth,
    bodyMaxHeight,
    onBodyHeight,
  };
}
