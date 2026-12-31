import type { HUDRect } from "../geometry";
import type { HUDEdge } from "../model";
import { inward } from "./flight-route.ts";

export const isDevice = (source: string) => source.startsWith("device:");

// Clockwise along the edge for outgoing messages, counterclockwise for
// incoming. If that end touches a corner, step inward clear of the strip.
export function devicePlace(
  edge: HUDEdge,
  incoming: boolean,
  strip: HUDRect,
  bubble: HUDRect,
  visible: HUDRect[],
  frame: Pick<HUDRect, "width" | "height">,
) {
  const n = inward[edge];
  const across = n.y !== 0;
  const sign = (incoming ? -1 : 1) * (across ? n.y : -n.x);
  const side = Math.min(42, Math.max(24, bubble.width));
  const reach = side / 2 + 7;
  const end = Math.max(
    ...[strip, ...visible].map(
      (r) =>
        sign * (across ? r.x : r.y) +
        (sign > 0 ? (across ? r.width : r.height) : 0),
    ),
  );
  const along = sign * (end + reach);
  const limit = across ? frame.width : frame.height;
  const clamp = (x: number, max: number) =>
    Math.max(reach, Math.min(x, max - reach));
  const at = clamp(along, limit);
  const step =
    at === along ? 0 : (across ? strip.height : strip.width) / 2 + reach;
  const center = across
    ? {
        x: at,
        y: clamp(bubble.y + bubble.height / 2 + n.y * step, frame.height),
      }
    : {
        x: clamp(bubble.x + bubble.width / 2 + n.x * step, frame.width),
        y: at,
      };
  return { center, side };
}
