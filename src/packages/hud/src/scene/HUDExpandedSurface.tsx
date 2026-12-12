import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { horizontal, type HUDRect } from "../geometry";
import { HUD_METRICS } from "../model";
import type { useNotchGeometry } from "./NotchSurface";
import { outsideSimplePanel } from "./simple-panel";
import { surfaceBorder } from "./simple-panel";
import { SurfaceContent, type SurfaceContentProps } from "./SurfaceContent";
import { usePanelServices } from "../PanelContext";
import { darkensWithSee, hudGround } from "./hud-ground";
import { useHUDGlass } from "./useHUDGlass";
import {
  GLASS_FADE,
  glassShape,
  materialized,
  panelGlassShapes,
} from "./glass-shape";

export function HUDExpandedSurface({
  config,
  edge,
  cardVisible,
  detached,
  peek,
  simplePeek,
  open,
  reduceMotion,
  dragging,
  frame,
  strip,
  flared,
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
}: Omit<SurfaceContentProps, "rowLight" | "bodyWidth"> & {
  cardVisible: boolean;
  detached: boolean;
  simplePeek: boolean;
  dragging: boolean;
  strip: HUDRect;
  flared: boolean;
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
  const from = {
    left: flared && horizontal(edge) ? strip.x - 8 : strip.x,
    top: strip.y,
    width: flared && horizontal(edge) ? strip.width + 16 : strip.width,
    height: strip.height,
    opacity: 0,
  };

  // A card beside a Simple dock is cut where the dock is, so the two never darken each other (Open
  // IslandRootView.outsidePanel); the full panel open round it is one piece with it (HUDMarkStrip).
  const enclosed = config.mode === "simple" && open && !detached;
  const cut =
    config.mode === "simple" && !enclosed
      ? outsideSimplePanel(strip, edge, metricsRadius)
      : undefined;

  // Over Clear glass where the look lets the desktop through, the glass follows the panel (useHUDGlass)
  // and the ground takes the look's transparency over it; solid where it cannot (a drag).
  const services = usePanelServices();
  const lay =
    config.solidTransparency > 0 && config.clearGlass
      ? services?.glass
      : undefined;
  // Over Liquid Glass a Simple panel or card fades with its glass (GLASS_FADE).
  const materialize = Boolean(lay) && config.mode !== "notch";
  const fadeFor = transition.duration ? GLASS_FADE : 0;
  const { settled, appear, leave } = materialized(
    frame,
    fadeFor,
    HUD_METRICS.ease,
  );
  const surface = useRef<HTMLDivElement>(null);
  const holder = useRef<HTMLDivElement>(null);
  const cardRadius = Math.min(
    peek ? (simplePeek ? targetSize.height / 2 : 14) : 22,
    targetSize.height / 2,
  );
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
        ? 26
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
    settleKey: `${config.mode} ${edge} ${detached} ${frame.x} ${frame.y} ${frame.width} ${frame.height}`,
    dark: !light,
    clear: config.glassStyle === "clear",
    measure: () => glassShape(surface.current, shapeOptions),
    target: endShape,
    collapsed: materialize ? endShape : collapsed,
    from: materialize ? endShape : undefined,
    tween: materialize ? fadeFor : transition.duration,
    reshape: materialize ? 0 : undefined,
  });
  const ground = lay
    ? hudGround(
        light,
        glassed ? 1 - config.solidTransparency : 1,
        darkensWithSee(config),
      ).fill
    : fill;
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
      style={{
        position: "absolute",
        inset: 0,
        zIndex: 2,
        pointerEvents: "none",
        clipPath: cut,
      }}
    >
      <AnimatePresence initial={false} custom={dragging}>
        {(config.mode === "notch" || cardVisible) && (
          <motion.div
            ref={surface}
            key={config.mode === "notch" ? "notch-shell" : "hud-card"}
            className={`hud-expanded-surface ${detached ? "hud-detached-card" : ""} ${peek ? "hud-peek" : ""}`}
            data-target-x={targetHit.x}
            data-target-y={targetHit.y}
            data-target-width={targetHit.width}
            data-target-height={targetHit.height}
            initial={
              config.mode === "notch"
                ? false
                : reduceMotion
                  ? false
                  : materialize
                    ? settled
                    : detached
                      ? {
                          left: frame.x,
                          top: frame.y,
                          width: frame.width,
                          height: frame.height,
                          scaleX: simplePeek && !horizontal(edge) ? 0.2 : 0.86,
                          scaleY: simplePeek && !horizontal(edge) ? 1 : 0.86,
                          opacity: 0,
                        }
                      : from
            }
            animate={
              config.mode === "notch"
                ? { opacity: 1 }
                : { ...settled, opacity: 1 }
            }
            variants={{
              gone: (moving: boolean) =>
                moving
                  ? { opacity: 0, transition: { duration: 0 } }
                  : materialize
                    ? { ...settled, transition: leave }
                    : reduceMotion || detached
                      ? { opacity: 0, scaleX: 0.86, scaleY: 0.86 }
                      : from,
            }}
            exit="gone"
            transition={materialize ? appear : transition}
            onPointerEnter={(e) => {
              if (!nativePointer) entered(e.altKey);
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
                : {}),
              zIndex: 2,
              pointerEvents: "auto",
              transformOrigin:
                edge === "top"
                  ? "top center"
                  : edge === "bottom"
                    ? "bottom center"
                    : edge === "left"
                      ? "left center"
                      : "right center",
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
              {cardVisible && (
                <motion.div
                  key="surface-content"
                  initial={false}
                  animate={{ opacity: 1 }}
                  exit={{
                    opacity: 0,
                    transition: { duration: reduceMotion ? 0 : 0.1 },
                  }}
                  style={{
                    position: "relative",
                    width: "100%",
                    height: "100%",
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
