import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { panelCornerRadius, type HUDRect } from "../geometry";
import { HUD_METRICS } from "../model";
import {
  closedSurfacePose,
  expandedOrigin,
  surfaceExitTarget,
} from "./expanded-origin";
import type { useNotchGeometry } from "./NotchSurface";
import { outsideSimplePanel, surfaceBorder } from "./simple-panel";
import { SurfaceContent, type SurfaceContentProps } from "./SurfaceContent";
import { PanelBackdrop, customSurfaceFill } from "../panel/PanelBackdrop";
import { usePanelServices } from "../PanelContext";
import {
  darkensWithSee,
  hudGround,
  panelTransparency,
  surfaceGlass,
} from "./hud-ground";
import { useHUDGlass } from "./useHUDGlass";
import {
  GLASS_FADE,
  frameBox,
  glassShape,
  materialized,
  panelGlassShapes,
} from "./glass-shape";

export function HUDExpandedSurface({
  screen,
  config,
  edge,
  cardVisible,
  hoverPhase,
  detached,
  peek,
  simplePeek,
  open,
  reduceMotion,
  dragging,
  frame,
  strip,
  surfaceFlare,
  metricsRadius,
  targetSize,
  notchTarget,
  notchGeometry,
  light,
  fill,
  outline,
  shadow,
  nativePointer,
  entered,
  domExited,
  ...content
}: Omit<SurfaceContentProps, "rowLight" | "bodyWidth" | "active"> & {
  screen: { width: number; height: number };
  cardVisible: boolean;
  hoverPhase?: string;
  detached: boolean;
  simplePeek: boolean;
  dragging: boolean;
  strip: HUDRect;
  metricsRadius: number;
  targetSize: { width: number; height: number };
  notchTarget: HUDRect;
  notchGeometry: ReturnType<typeof useNotchGeometry>;
  fill: string;
  outline: string;
  /** The ground's shadow, fading with its transparency. */
  shadow: string;
  nativePointer?: unknown;
  entered: (optionDown?: boolean) => void;
  domExited: (event?: { relatedTarget?: EventTarget | null }) => void;
}) {
  // A hardware notch's row stays dark whatever the appearance, at rest and
  // while a reminder shows its wings, so it stays one with the camera
  // housing: black. What opens out of the row takes the look itself (Open
  // HUDLook.inNotchRow). A closing panel keeps its own look while it shrinks and the row's takes over once it is
  // back in the row; at once, a light panel would turn into a black block.
  const atNotchRow =
    config.mode === "notch" && config.hasNotch && !open && !peek;
  const settle = reduceMotion ? 0 : HUD_METRICS.duration;
  const [rowSettled, setRowSettled] = useState(atNotchRow);
  useEffect(() => {
    if (!atNotchRow) {
      setRowSettled(false);
      return;
    }
    if (settle === 0) {
      setRowSettled(true);
      return;
    }
    const timer = setTimeout(() => setRowSettled(true), settle * 1000);
    return () => clearTimeout(timer);
  }, [atNotchRow, settle]);
  const inNotchRow = atNotchRow && rowSettled;
  const rowLight = inNotchRow ? false : light;
  // The frame's outline (border-box), and the body's width inside it and its
  // padding once the frame has its final size.
  const border = surfaceBorder(config.mode, detached, simplePeek);
  const { left, right } = content.surfacePadding;
  const bodyWidth = frame.width - 2 * border - left - right;
  const transition = {
    duration: reduceMotion || dragging ? 0 : 0.4,
    ease: HUD_METRICS.ease,
  };
  // Pre-warm the heavy panel tree during the hover delay (`opening`) so Frame 0
  // of expansion only flips composited opacity/scale instead of cold-mounting.
  const willSimplePeek =
    config.mode === "simple" &&
    config.separatesAgents &&
    detached &&
    !content.request &&
    !content.event;
  // Whether the mounted card was revealed, until it has left: one only
  // pre-warmed leaves at once, and one still closing is not pre-warmed again,
  // which would hide it mid-way.
  const wasShownRef = useRef(false);
  if (cardVisible) wasShownRef.current = true;
  const wasShown = wasShownRef.current;
  const hasLeft = () => {
    wasShownRef.current = false;
  };
  const prewarming =
    !dragging &&
    !cardVisible &&
    !wasShown &&
    hoverPhase === "opening" &&
    !willSimplePeek;
  const renderContent = cardVisible || prewarming;

  // A card beside a Simple dock is cut where the dock is, so the two never darken each other (Open
  // IslandRootView.outsidePanel); the full panel open round it is one piece with it (HUDMarkStrip).
  const enclosed = config.mode === "simple" && open && !detached;
  const cut =
    config.mode === "simple" && !enclosed
      ? outsideSimplePanel(strip, edge, metricsRadius, screen)
      : undefined;

  // Over Clear glass where the look lets the desktop through, the glass follows the panel (useHUDGlass)
  // and the ground takes the look's transparency over it; solid where it cannot (a drag).
  const services = usePanelServices();
  const panelSurface = config.panelSurface;
  const panelSee = panelTransparency(config);
  const panelGlass = surfaceGlass(panelSurface);
  const lay = panelSee > 0 && panelGlass.on ? services?.glass : undefined;
  // Over Liquid Glass a Simple panel or card fades with its glass (GLASS_FADE).
  const materialize = Boolean(lay) && config.mode !== "notch";
  const fadeFor = transition.duration ? GLASS_FADE : 0;
  const { settled, appear } = materialized(frame, fadeFor, HUD_METRICS.ease);
  // The panel opens and closes by scale and opacity alone, laid out at its
  // frame throughout; over Liquid Glass by opacity alone. Its frame tweens
  // only where it changes while the panel shows.
  const box = frameBox(frame);
  const closedPose = materialize
    ? { scaleX: settled.scaleX, scaleY: settled.scaleY, opacity: 0 }
    : closedSurfacePose(edge, frame, strip, detached, simplePeek);
  const surface = useRef<HTMLDivElement>(null);
  const holder = useRef<HTMLDivElement>(null);
  const cardRadius = Math.min(
    peek ? (simplePeek ? targetSize.height / 2 : 14) : 22,
    targetSize.height / 2,
  );
  // The open panel's corners are its look's (panelSurface.cornerRadius).
  const panelRadius = panelCornerRadius(config);
  const shapeOptions = {
    mode: config.mode,
    detached,
    whole: enclosed,
    edge,
    strip,
    flare: surfaceFlare,
    // A notch that shows a card without opening keeps its smaller corners.
    radius: detached
      ? cardRadius
      : open || config.mode === "simple"
        ? panelRadius
        : Math.max(metricsRadius, 14),
  };
  // Every mode's panel tweens to `frame`, in its holder's points.
  const { endShape, collapsed } = panelGlassShapes(
    () => holder.current,
    frame,
    shapeOptions,
  );
  const glassed = useHUDGlass({
    name: "panel",
    lay,
    active: cardVisible && !dragging,
    settleKey: `${config.mode} ${edge} ${detached} ${frame.x} ${frame.y} ${frame.width} ${frame.height} ${shapeOptions.radius}`,
    dark: !light,
    clear: panelGlass.style === "clear",
    measure: () => glassShape(surface.current, shapeOptions),
    target: endShape,
    collapsed: materialize ? endShape : collapsed,
    from: materialize ? endShape : undefined,
    tween: materialize ? fadeFor : transition.duration,
    reshape: materialize ? 0 : undefined,
  });
  const panelDarkens = darkensWithSee({
    clearGlass: panelGlass.on,
    glassStyle: panelGlass.style,
  });
  const ground = lay
    ? hudGround(light, glassed ? 1 - panelSee : 1, panelDarkens).fill
    : fill;
  const surfaceAlpha = lay ? (glassed ? 1 - panelSee : 1) : 1 - panelSee;
  const surfaceGround = customSurfaceFill(panelSurface, surfaceAlpha) ?? ground;
  const fade = lay && glassed ? "140ms ease" : "0ms";
  const targetHit =
    config.mode === "notch"
      ? notchTarget
      : cardVisible
        ? frame
        : { x: frame.x, y: frame.y, width: 0, height: 0 };

  return (
    <div
      ref={holder}
      className="hud-surface-holder"
      style={{
        position: "absolute",
        inset: 0,
        zIndex: 2,
        pointerEvents: "none",
        clipPath: cut,
      }}
    >
      <AnimatePresence
        initial={false}
        custom={{ moving: dragging, shown: wasShown }}
        onExitComplete={hasLeft}
      >
        {(config.mode === "notch" || renderContent) && (
          <motion.div
            ref={surface}
            key={config.mode === "notch" ? "notch-shell" : "hud-card"}
            className={`hud-expanded-surface ${detached ? "hud-detached-card" : ""} ${peek ? "hud-peek" : ""}`}
            data-target-x={targetHit.x}
            data-target-y={targetHit.y}
            data-target-width={targetHit.width}
            data-target-height={targetHit.height}
            initial={
              config.mode === "notch" || reduceMotion
                ? false
                : { ...box, ...closedPose }
            }
            animate={
              config.mode === "notch"
                ? { opacity: 1 }
                : cardVisible
                  ? { ...box, scaleX: 1, scaleY: 1, opacity: 1 }
                  : { ...box, ...closedPose, transition: { duration: 0 } }
            }
            variants={{
              gone: ({ moving, shown }: { moving: boolean; shown: boolean }) =>
                surfaceExitTarget(closedPose, {
                  moving,
                  shown,
                  reduceMotion,
                }),
            }}
            exit="gone"
            transition={materialize ? appear : transition}
            onPointerEnter={(e) => {
              if (!nativePointer && cardVisible) entered(e.altKey);
            }}
            onPointerLeave={domExited}
            style={{
              position: "absolute",
              ...(config.mode === "notch"
                ? {
                    left: notchGeometry.x,
                    top: notchGeometry.y,
                    width: notchGeometry.width,
                    height: notchGeometry.height,
                  }
                : {
                    willChange: "transform, opacity",
                    visibility: prewarming ? "hidden" : "visible",
                  }),
              zIndex: 2,
              pointerEvents:
                config.mode === "notch" || cardVisible ? "auto" : "none",
              transformOrigin: expandedOrigin(edge, frame, strip),
              overflow: config.mode === "notch" ? "visible" : "hidden",
              borderRadius: detached
                ? cardRadius
                : config.mode === "simple"
                  ? panelRadius
                  : 0,
              background:
                detached || config.mode === "simple"
                  ? surfaceGround
                  : "transparent",
              // New corners ease in as the notch's path does (useNotchGeometry).
              transition: `background-color ${fade}${
                reduceMotion
                  ? ""
                  : `, border-radius ${HUD_METRICS.duration}s cubic-bezier(${HUD_METRICS.ease.join(", ")})`
              }`,
              // The Simple line is the panel growing: no outline of its own.
              border: border ? `${border}px solid ${outline}` : "none",
              boxShadow: config.mode === "notch" ? undefined : shadow,
            }}
          >
            {config.mode === "notch" && (
              <svg
                aria-hidden="true"
                style={{
                  position: "absolute",
                  inset: 0,
                  width: "100%",
                  height: "100%",
                  overflow: "visible",
                  pointerEvents: "none",
                  // A layer of its own. Painted into the window's layer, WebKit does not clear the shadow below the
                  // shape when it shrinks, and grey bands stay on screen after the panel closes.
                  willChange: "transform",
                  filter:
                    cardVisible || !config.hasNotch
                      ? "drop-shadow(0 9px 15px #00000022)"
                      : undefined,
                }}
              >
                <motion.path
                  d={notchGeometry.path}
                  fill={inNotchRow ? "#000" : surfaceGround}
                  style={{ transition: `fill ${fade}` }}
                  stroke={outline}
                  strokeWidth={0.7}
                />
              </svg>
            )}
            <AnimatePresence initial={false} onExitComplete={hasLeft}>
              {renderContent && (
                <motion.div
                  key="surface-content"
                  initial={false}
                  animate={{
                    opacity: cardVisible ? 1 : 0,
                    transition: { duration: 0 },
                  }}
                  exit={{
                    opacity: 0,
                    transition: { duration: reduceMotion ? 0 : 0.1 },
                  }}
                  style={{
                    position: "relative",
                    width: "100%",
                    height: "100%",
                    pointerEvents: cardVisible ? "auto" : "none",
                    visibility: cardVisible ? "visible" : "hidden",
                    clipPath:
                      config.mode === "notch" ? notchGeometry.clip : undefined,
                  }}
                >
                  {!inNotchRow && <PanelBackdrop style={panelSurface} />}
                  <div
                    style={{
                      position: "relative",
                      zIndex: 1,
                      width: "100%",
                      height: "100%",
                    }}
                  >
                    <SurfaceContent
                      config={config}
                      edge={edge}
                      frame={frame}
                      peek={peek}
                      open={open}
                      // Simple mode mounts the outer card and content together on
                      // reveal in `main` (skipping SurfaceContent's 120 ms inner
                      // fade); keep Simple pre-warmed content ready at opacity 1
                      // so reveal never adds a blank delay, while Notch still
                      // defers its inner slide-in until `cardVisible`.
                      active={config.mode === "notch" ? cardVisible : true}
                      reduceMotion={reduceMotion}
                      surfaceFlare={surfaceFlare}
                      light={light}
                      rowLight={rowLight}
                      {...content}
                      bodyWidth={bodyWidth}
                    />
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
