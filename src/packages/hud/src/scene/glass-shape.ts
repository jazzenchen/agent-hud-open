import type { HUDRect } from "../geometry";
import type { HUDEdge } from "../model";
import type { GlassShape } from "../PanelContext";

/** Where the glass goes behind the open panel, measured from the panel as it
 * is drawn: inside a notch panel's shoulders and reaching above the window's
 * top, so the glass's own upper corners fall outside it; a Simple card up
 * to the dock, which keeps its own ground; the full panel whole. `box`, when
 * given, stands for the panel's box as it will be once its tween ends, so
 * the glass can be laid, hidden, before it gets there. */
export function glassShape(
  element: HTMLElement | null,
  {
    mode,
    edge,
    strip,
    flare,
    radius,
    whole = false,
  }: {
    mode: "notch" | "simple";
    detached: boolean;
    edge: HUDEdge;
    strip: HUDRect;
    flare: number;
    radius: number;
    /** The full panel open round the dock: its whole box. */
    whole?: boolean;
  },
  box: Pick<
    DOMRect,
    "left" | "top" | "right" | "bottom" | "width" | "height"
  > | null = element?.getBoundingClientRect() ?? null,
): GlassShape | null {
  if (!element || !box) return null;
  if (box.width < 1 || box.height < 1) return null;
  if (mode === "notch")
    return {
      x: box.left + flare,
      y: box.top - 40,
      width: box.width - 2 * flare,
      height: box.height + 40,
      radius,
    };
  // A card stops at the dock too: a peek's line starts behind it, and its
  // glass would show through the dock as a second outline.
  if (whole)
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

/** The glass behind a dock folded flush against `edge` (a tab rounded only
 * on its other side): the folded strip's box reaching `radius` past the
 * edge, so the glass's own corners on that side fall off the screen and
 * the side against the edge reads square, as the tab is drawn. */
export function flushGlassShape(
  box: Pick<DOMRect, "left" | "top" | "width" | "height">,
  edge: HUDEdge,
  radius: number,
): GlassShape | null {
  if (box.width < 1 || box.height < 1) return null;
  const r = Math.max(0, radius);
  const across = edge === "top" || edge === "bottom";
  return {
    x: edge === "left" ? box.left - r : box.left,
    y: edge === "top" ? box.top - r : box.top,
    width: box.width + (across ? 0 : r),
    height: box.height + (across ? r : 0),
    radius: r,
  };
}

/** Where the open panel's glass goes as the panel closes, and comes from as
 * it opens when the panel cannot be measured there: back into the notch's
 * row, into the Simple dock's outer side, or a card shrunk as it is
 * (by 0.86, about the edge it opens from). In the page's points; `origin`
 * is where the panel's holder lies in them. */
export function collapsedGlassShape(
  target: GlassShape,
  {
    mode,
    detached,
    edge,
    strip,
    origin,
  }: {
    mode: "notch" | "simple";
    detached: boolean;
    edge: HUDEdge;
    strip: HUDRect;
    origin: { left: number; top: number };
  },
): GlassShape {
  const { x, y, width, height, radius } = target;
  const right = x + width;
  const bottom = y + height;
  if (detached) {
    const w = width * 0.86;
    const h = height * 0.86;
    const cx = x + width / 2;
    const cy = y + height / 2;
    const at = {
      top: { x: cx - w / 2, y },
      bottom: { x: cx - w / 2, y: bottom - h },
      left: { x, y: cy - h / 2 },
      right: { x: right - w, y: cy - h / 2 },
    }[edge];
    return { ...at, width: w, height: h, radius };
  }
  if (mode === "notch") {
    const rowBottom = origin.top + strip.y + strip.height;
    return {
      x: origin.left + strip.x,
      y,
      width: Math.max(1, strip.width),
      height: Math.max(1, rowBottom - y),
      radius,
    };
  }
  // A Simple panel tweens out of the dock and back into it: a line as long
  // as the dock, along the dock's outer side.
  const left = origin.left + strip.x;
  const top = origin.top + strip.y;
  switch (edge) {
    case "top":
      return {
        x: left,
        y: top + strip.height,
        width: strip.width,
        height: 1,
        radius,
      };
    case "bottom":
      return { x: left, y: top - 1, width: strip.width, height: 1, radius };
    case "left":
      return {
        x: left + strip.width,
        y: top,
        width: 1,
        height: strip.height,
        radius,
      };
    case "right":
      return { x: left - 1, y: top, width: 1, height: strip.height, radius };
  }
}

/** The glass behind the open panel once its tween ends: `glassShape` for the
 * panel at `frame`, in its holder's points. */
export function frameGlassShape(
  holder: HTMLElement | null,
  frame: HUDRect,
  options: Parameters<typeof glassShape>[1],
): GlassShape | null {
  const box = holder?.getBoundingClientRect();
  if (!box) return null;
  const left = box.left + frame.x;
  const top = box.top + frame.y;
  return glassShape(holder, options, {
    left,
    top,
    right: left + frame.width,
    bottom: top + frame.height,
    width: frame.width,
    height: frame.height,
  });
}

/** A frame as the panel's motion values: where it ends its tween. */
export function frameBox(frame: HUDRect) {
  return {
    left: frame.x,
    top: frame.y,
    width: frame.width,
    height: frame.height,
  };
}

/** How a panel over Liquid Glass shows: as the system's glass
 * materializes (SwiftUI's glassEffectTransition(.materialize): "fade in
 * content and animate in or out the glass material", matching no
 * geometry). Panel and glass fade in and out together, in place, over the
 * same time on the same curve; neither changes shape while the other is
 * on screen, so a glass laid as a sibling behind the page never has to
 * keep up with a moving one, and never shows empty. */
export const GLASS_FADE = 0.25;

/** A panel that materializes at `frame`: its motion values there, faded
 * out, and transitions that take its place and size at once and fade it
 * in and out over `seconds` on `ease`. */
export function materialized(
  frame: HUDRect,
  seconds: number,
  ease: [number, number, number, number],
) {
  const box = frameBox(frame);
  const atOnce = Object.fromEntries(
    [...Object.keys(box), "scaleX", "scaleY"].map((key) => [
      key,
      { duration: 0 },
    ]),
  );
  const fade = { ...atOnce, opacity: { duration: seconds, ease } };
  return {
    settled: { ...box, scaleX: 1, scaleY: 1, opacity: 0 },
    appear: fade,
    leave: fade,
  };
}

/** The open panel's glass where its tween ends (`endShape`) and where it
 * goes as it closes (`collapsed`), measured from its holder when asked. */
export function panelGlassShapes(
  holder: () => HTMLElement | null,
  frame: HUDRect,
  options: Parameters<typeof glassShape>[1] & { detached: boolean },
) {
  const endShape = () => frameGlassShape(holder(), frame, options);
  const collapsed = () => {
    const end = endShape();
    const origin = holder()?.getBoundingClientRect();
    return end && origin
      ? collapsedGlassShape(end, { ...options, origin })
      : end;
  };
  return { endShape, collapsed };
}
