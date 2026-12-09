import { useEffect, useLayoutEffect, useRef } from "react";
import { motion, useIsPresent } from "motion/react";
import { ClipboardCopy, Hand, MessageSquareText, Send } from "lucide-react";
import type { HUDRect } from "../geometry";
import { HUD_METRICS } from "../model";
import { useGround } from "../ground";
import { alertInk, alertText } from "../tokens";
import { endBadge, ringPath, type EndSide } from "./end-geometry";
import type { EndFade } from "./useParkedEnds";
import { useT } from "@agent-hud/ui/format-context";
import type { GlassShape } from "../PanelContext";
import { glassFill } from "../scene/hud-ground";
import { useHUDGlass } from "../scene/useHUDGlass";

const box = (rect: HUDRect) => ({
  left: rect.x,
  top: rect.y,
  width: rect.width,
  height: rect.height,
});

/** The tail's countdown, drawn as the bubble's own hairline lit up: full
 * when a round starts, gone when its oldest message goes. It stops with the
 * round's clock. `track` is the unlit hairline where the bubble has none. */
function FadeRing({
  width,
  height,
  fade,
  color,
  track,
}: {
  width: number;
  height: number;
  fade: EndFade;
  color: string;
  track?: string;
}) {
  const ring = ringPath(width, height, 0.5);
  const line = useRef<SVGPathElement>(null);
  const run = useRef<Animation | null>(null);
  // Where the round was, so a ring redrawn for a wider pill goes on from there.
  const kept = useRef({ cycle: fade.cycle, time: 0 });
  useLayoutEffect(() => {
    const element = line.current;
    if (!element?.animate) return;
    if (kept.current.cycle !== fade.cycle)
      kept.current = { cycle: fade.cycle, time: 0 };
    const animation = element.animate(
      [{ strokeDashoffset: 0 }, { strokeDashoffset: ring.length }],
      // In small steps, about 20 a second: a hairline this slow needs no
      // more, and each step repaints it.
      {
        duration: fade.ms,
        easing: `steps(${Math.round(fade.ms / 50)}, end)`,
        fill: "forwards",
      },
    );
    animation.currentTime = kept.current.time;
    if (fade.paused) animation.pause();
    run.current = animation;
    return () => {
      kept.current.time = Number(animation.currentTime ?? 0);
      animation.cancel();
    };
  }, [fade.cycle, ring.length, fade.ms]);
  useEffect(() => {
    if (fade.paused) run.current?.pause();
    else run.current?.play();
  }, [fade.paused]);
  return (
    <svg
      aria-hidden="true"
      width={width}
      height={height}
      style={{ position: "absolute", inset: 0, overflow: "visible" }}
    >
      {track && <path d={ring.d} fill="none" stroke={track} strokeWidth={1} />}
      <path
        ref={line}
        d={ring.d}
        fill="none"
        stroke={color}
        strokeWidth={1}
        strokeDasharray={`${ring.length} ${ring.length}`}
      />
    </svg>
  );
}

/** One end of the dock: a circle with its icon, and how many wait there in a
 * badge on its edge (none at the clipboard's end while its draft is empty).
 * On a Simple dock the circle has the dock's own ground and hairline; in the
 * notch it has none of its own. The tail's hairline runs down to when its
 * oldest message goes, the clipboard's to when its copy's bubble goes. */
export function EndPill({
  side,
  rect,
  count,
  grounded,
  light,
  fill,
  outline,
  glass,
  transparency,
  clearGlass,
  fade,
  reduceMotion,
  onEnter,
  onLeave,
  onPick,
}: {
  side: EndSide;
  rect: HUDRect;
  count: number;
  /** A bubble of its own, on a ground with a hairline: on a Simple dock, or
   * beside a notch whose bubbles don't merge. Inside the notch's wing it has
   * none. */
  grounded: boolean;
  light: boolean;
  fill: string;
  outline: string;
  /** Glass behind the circle on a Simple dock, where the system has it. */
  glass?: (
    name: string,
    shape: GlassShape | null,
    dark: boolean,
    clear: boolean,
  ) => Promise<boolean>;
  /** The dock's transparency, which the circle's ground fades to over glass. */
  transparency: number;
  /** The clear glass rather than the frosted one. */
  clearGlass: boolean;
  fade: EndFade;
  reduceMotion: boolean;
  onEnter: (altKey: boolean) => void;
  onLeave: (event: { relatedTarget?: EventTarget | null }) => void;
  onPick: () => void;
}) {
  const t = useT();
  const ground = useGround(light);
  const thick = Math.min(rect.width, rect.height);
  const badge = endBadge(thick, count);
  const head = side === "head";
  const clip = side === "clip";
  const held = side === "held";
  const Icon = head
    ? Hand
    : held
      ? Send
      : clip
        ? ClipboardCopy
        : MessageSquareText;
  const accent = clip
    ? alertInk(0.86, ground)
    : alertText(head ? "warning" : "turn", ground);
  // Its own glass once it has popped in and while it stays; solid till then.
  const present = useIsPresent();
  const circle = useRef<HTMLDivElement>(null);
  const lay = grounded ? glass : undefined;
  const glassed = useHUDGlass({
    name: `end-${side}`,
    lay,
    active: present,
    settleKey: `${rect.x} ${rect.y} ${rect.width} ${rect.height}`,
    dark: !light,
    clear: clearGlass,
    measure: () => {
      const box = circle.current?.getBoundingClientRect();
      return box && box.width >= 1
        ? {
            x: box.left,
            y: box.top,
            width: box.width,
            height: box.height,
            radius: box.width / 2,
          }
        : null;
    },
  });
  const circleFill = lay
    ? glassFill(light, transparency, true, glassed, clearGlass)
    : fill;
  return (
    <motion.div
      ref={circle}
      className="hud-dock-end"
      data-end={side}
      role="button"
      aria-label={
        head
          ? t("{{count}} requests waiting", { count })
          : held
            ? t("{{count}} messages not delivered", { count })
            : clip
              ? t("Send what you copied")
              : t("{{count}} messages", { count })
      }
      // Only opacity and scale move: they run on the compositor, so the pop
      // keeps its pace while the page is busy.
      initial={reduceMotion ? false : { opacity: 0, scale: 0.55 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={reduceMotion ? { opacity: 0 } : { opacity: 0, scale: 0.55 }}
      transition={{
        duration: reduceMotion ? 0 : HUD_METRICS.duration,
        ease: HUD_METRICS.ease,
      }}
      onPointerEnter={(event) => onEnter(event.altKey)}
      onPointerLeave={onLeave}
      onClick={onPick}
      style={{
        position: "absolute",
        ...box(rect),
        zIndex: 3,
        borderRadius: "50%",
        background: grounded ? circleFill : "transparent",
        boxShadow: grounded ? `inset 0 0 0 1px ${outline}` : undefined,
        cursor: "default",
        userSelect: "none",
      }}
    >
      {!head && !held && fade.ms > 0 && (
        <FadeRing
          width={rect.width}
          height={rect.height}
          fade={fade}
          color={alertInk(0.55, ground)}
          track={grounded ? undefined : alertInk(0.16, ground)}
        />
      )}
      <span
        style={{
          position: "absolute",
          inset: 0,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon
          size={badge.icon}
          strokeWidth={2}
          color={accent}
          aria-hidden="true"
        />
      </span>
      {count > 0 && (
        <motion.span
          key={count}
          aria-hidden="true"
          initial={reduceMotion ? false : { scale: 1.35 }}
          animate={{ scale: 1 }}
          transition={{ duration: 0.3, ease: HUD_METRICS.ease }}
          style={{
            position: "absolute",
            left: badge.x,
            top: badge.y,
            height: badge.size,
            minWidth: badge.size,
            translate: "-50% -50%",
            padding: "0 3px",
            boxSizing: "border-box",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            borderRadius: badge.size / 2,
            // The badge wears the dock's own ground and hairline.
            background: fill,
            boxShadow: `inset 0 0 0 1px ${outline}`,
            color: alertInk(0.92, ground),
            fontSize: badge.font,
            fontWeight: 400,
            lineHeight: 1,
            fontVariantNumeric: "tabular-nums",
          }}
        >
          {badge.label}
        </motion.span>
      )}
    </motion.div>
  );
}
