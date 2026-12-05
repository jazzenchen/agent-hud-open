import type { HUDRect } from "../geometry";
import type { HUDEdge } from "../model";

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));
const horizontal = (edge: HUDEdge) => edge === "top" || edge === "bottom";

export type SurfacePose = {
  scaleX: number;
  scaleY: number;
  opacity: number;
};

/** CSS transform-origin anchored to the resting strip's center along its docked
 * edge so composited scale transitions grow out of the strip without shifting
 * away from corner placements. */
export function expandedOrigin(
  edge: HUDEdge,
  frame: HUDRect,
  strip: HUDRect,
): string {
  const xPercent =
    frame.width > 0
      ? clamp(
          ((strip.x + strip.width / 2 - frame.x) / frame.width) * 100,
          0,
          100,
        )
      : 50;
  const yPercent =
    frame.height > 0
      ? clamp(
          ((strip.y + strip.height / 2 - frame.y) / frame.height) * 100,
          0,
          100,
        )
      : 50;
  if (edge === "top") return `${xPercent.toFixed(1)}% 0%`;
  if (edge === "bottom") return `${xPercent.toFixed(1)}% 100%`;
  if (edge === "left") return `0% ${yPercent.toFixed(1)}%`;
  return `100% ${yPercent.toFixed(1)}%`;
}

/** Shared closed pose for both opening and closing Simple surfaces so enter and
 * exit mirror each other. Docked panels collapse to 0 along the docked axis so
 * pre-warmed cards have zero bounding-box area until revealed. */
export function closedSurfacePose(
  edge: HUDEdge,
  frame: HUDRect,
  strip: HUDRect,
  detached: boolean,
  simplePeek: boolean,
): SurfacePose {
  if (detached) {
    return {
      scaleX: simplePeek && !horizontal(edge) ? 0.2 : 0.86,
      scaleY: simplePeek && !horizontal(edge) ? 1 : 0.86,
      opacity: 0,
    };
  }
  if (horizontal(edge)) {
    const ratio = frame.width > 0 ? strip.width / frame.width : 0.92;
    return { scaleX: clamp(ratio, 0.35, 0.92), scaleY: 0, opacity: 0 };
  }
  const ratio = frame.height > 0 ? strip.height / frame.height : 0.92;
  return { scaleX: 0, scaleY: clamp(ratio, 0.35, 0.92), opacity: 0 };
}

/** Exit target for AnimatePresence: never animates a card that was only
 * pre-warmed (never shown) or dismissed by dragging. */
export function surfaceExitTarget(
  closed: SurfacePose,
  {
    moving,
    shown,
    reduceMotion,
  }: { moving: boolean; shown: boolean; reduceMotion: boolean },
) {
  if (moving || !shown) return { ...closed, transition: { duration: 0 } };
  if (reduceMotion) return { opacity: 0 };
  return closed;
}
