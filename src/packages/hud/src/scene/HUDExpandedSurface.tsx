import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import type { HUDRect } from "../geometry";
import { HUD_METRICS } from "../model";
import {
  closedSurfacePose,
  expandedOrigin,
  surfaceExitTarget,
} from "./expanded-origin";
import type { useNotchGeometry } from "./NotchSurface";
import { outsideSimplePanel } from "./simple-panel";
import { surfaceBorder } from "./simple-panel";
import { SurfaceContent, type SurfaceContentProps } from "./SurfaceContent";
import { usePanelServices } from "../PanelContext";
import { darkensWithSee, hudGround } from "./hud-ground";
import { useHUDGlass } from "./useHUDGlass";
import { glassShape } from "./glass-shape";

export function HUDExpandedSurface({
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
  cardVisible: boolean;
  hoverPhase?: string;
  detached: boolean;
  simplePeek: boolean;
  dragging: boolean;
  strip: HUDRect;
  metricsRadius: number;
  targetSize: { width: number; height: number };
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
  const prewarming =
    !dragging && !cardVisible && hoverPhase === "opening" && !willSimplePeek;
  const renderContent = cardVisible || prewarming;
  // Track whether this mounted card was ever revealed so a pre-warmed card that
  // aborts during the hover delay unmounts at 0 ms without expanding into clicks.
  const wasShownRef = useRef(false);
  if (cardVisible) wasShownRef.current = true;
  const wasShown = wasShownRef.current;
  useEffect(() => {
    if (!renderContent) wasShownRef.current = false;
  }, [renderContent]);
  const closedPose = closedSurfacePose(
    edge,
    frame,
    strip,
    detached,
    simplePeek,
  );

  // What opens beside a Simple dock is cut where the dock is: it grows from behind the dock, the dock keeps its own
  // ground whatever is open, and over a see-through look the two would darken each other (Open
  // IslandRootView.outsidePanel). The usage panel too: it can be shorter than the dock, which then reaches past it.
  const cut =
    config.mode === "simple"
      ? outsideSimplePanel(strip, edge, metricsRadius)
      : undefined;

  // With Clear glass on, where the system has glass and the look lets the
  // desktop through, the panel opens solid and, once still, the glass goes
  // behind it and its ground fades to the look's transparency; it is solid
  // again the moment it moves or closes, as the glass cannot follow its
  // tweens. Without Clear glass the panel is simply see-through.
  const services = usePanelServices();
  const lay =
    config.solidTransparency > 0 && config.clearGlass
      ? services?.glass
      : undefined;
  const surface = useRef<HTMLDivElement>(null);
  const cardRadius = Math.min(
    peek ? (simplePeek ? targetSize.height / 2 : 14) : 22,
    targetSize.height / 2,
  );
  const glassed = useHUDGlass({
    name: "panel",
    lay,
    active: cardVisible && open && !peek && !simplePeek && !dragging,
    settleKey: `${config.mode} ${edge} ${detached} ${frame.x} ${frame.y} ${frame.width} ${frame.height}`,
    dark: !light,
    clear: config.glassStyle !== "regular",
    measure: () =>
      glassShape(surface.current, {
        mode: config.mode,
        detached,
        edge,
        strip,
        flare: surfaceFlare,
        radius: detached ? cardRadius : 26,
      }),
  });
  const ground = lay
    ? hudGround(
        light,
        glassed ? 1 - config.solidTransparency : 1,
        darkensWithSee(config),
      ).fill
    : fill;
  const fade = lay && glassed ? "280ms ease" : "0ms";

  return (
    <div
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
      >
        {(config.mode === "notch" || renderContent) && (
          <motion.div
            ref={surface}
            key={config.mode === "notch" ? "notch-shell" : "hud-card"}
            className={`hud-expanded-surface ${detached ? "hud-detached-card" : ""} ${peek ? "hud-peek" : ""}`}
            initial={
              config.mode === "notch" || reduceMotion ? false : closedPose
            }
            animate={
              config.mode === "notch"
                ? { opacity: 1 }
                : cardVisible
                  ? { scaleX: 1, scaleY: 1, opacity: 1 }
                  : { ...closedPose, transition: { duration: 0 } }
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
            transition={transition}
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
                    left: frame.x,
                    top: frame.y,
                    width: frame.width,
                    height: frame.height,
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
                  ? 26
                  : 0,
              background:
                detached || config.mode === "simple" ? ground : "transparent",
              transition: `background-color ${fade}`,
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
                  fill={inNotchRow ? "#000" : ground}
                  style={{ transition: `fill ${fade}` }}
                  stroke={outline}
                  strokeWidth={0.7}
                />
              </svg>
            )}
            <AnimatePresence initial={false}>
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
                </motion.div>
              )}
            </AnimatePresence>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
