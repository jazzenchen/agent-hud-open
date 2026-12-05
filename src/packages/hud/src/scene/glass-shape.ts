import type { HUDRect } from "../geometry";
import type { HUDEdge } from "../model";
import type { GlassShape } from "../PanelContext";

/** Where the glass goes behind the open panel, measured from the panel as it
 * is drawn: inside a notch panel's shoulders and reaching above the window's
 * top, so the glass's own upper corners fall outside it; a Simple panel up
 * to the dock, which keeps its own ground; a card as it is. */
export function glassShape(
  element: HTMLElement | null,
  {
    mode,
    detached,
    edge,
    strip,
    flare,
    radius,
  }: {
    mode: "notch" | "simple";
    detached: boolean;
    edge: HUDEdge;
    strip: HUDRect;
    flare: number;
    radius: number;
  },
): GlassShape | null {
  if (!element) return null;
  const box = element.getBoundingClientRect();
  if (box.width < 1 || box.height < 1) return null;
  if (mode === "notch")
    return {
      x: box.left + flare,
      y: box.top - 40,
      width: box.width - 2 * flare,
      height: box.height + 40,
      radius,
    };
  if (detached)
    return {
      x: box.left,
      y: box.top,
      width: box.width,
      height: box.height,
      radius,
    };
  const scene = element.closest(".hud-scene")?.getBoundingClientRect();
  const dx = scene?.left ?? 0;
  const dy = scene?.top ?? 0;
  let { left, top, right, bottom } = box;
  if (edge === "right") right = Math.min(right, dx + strip.x);
  if (edge === "left") left = Math.max(left, dx + strip.x + strip.width);
  if (edge === "top") top = Math.max(top, dy + strip.y + strip.height);
  if (edge === "bottom") bottom = Math.min(bottom, dy + strip.y);
  if (right - left < 1 || bottom - top < 1) return null;
  return { x: left, y: top, width: right - left, height: bottom - top, radius };
}
