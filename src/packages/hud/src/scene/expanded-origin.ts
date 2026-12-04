import type { HUDRect } from "../geometry";
import type { HUDEdge } from "../model";

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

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
