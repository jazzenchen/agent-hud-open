// Where the dock's ends sit. The head holds the requests that wait for the
// person, and the held end, just past it, the messages between agents that
// wait for them; the tail holds the messages that came in, and the
// clipboard's end, just past the tail, the person's latest copy. Pure
// geometry, no DOM.
import type { HUDRect, StripMetrics } from "../geometry.ts";
import type { HUDConfig, HUDEdge } from "../model.ts";
import { simplePanelRect } from "../scene/simple-panel.ts";

export type EndSide = "head" | "held" | "tail" | "clip";
export const END_SIDES: readonly EndSide[] = ["head", "held", "tail", "clip"];

export interface DockEndsGeometry {
  head: HUDRect;
  held: HUDRect;
  tail: HUDRect;
  clip: HUDRect;
  /** How far the notch grows on each side to hold the ends that show: the
   * held end grows the head's side, the clipboard's end the tail's. None
   * when the ends stay bubbles of their own beside it. */
  wings: { head: number; tail: number };
  /** How far the ends that show reach past the strip on each side, merged
   * into the notch or not: the robots of a flight stand outside them. */
  reach: { head: number; tail: number };
  /** The pill's short side. */
  thick: number;
}

/** Between the dock and an end, and between the two ends. */
const GAP = 6;
/** Room around an end inside the notch's wing. */
const WING_PADDING = 7;
/** The notch's shoulders, where it flares into the screen's top: a bubble
 * of its own stands this much further out (the notch's own `flare`). */
const NOTCH_SHOULDER = 8;

const clamp = (value: number, low: number, high: number) =>
  Math.min(high, Math.max(low, value));

/** An end of `thick` holds its icon alone, a little smaller than the dock's
 * logos; the number sits in a small badge on its top-right edge. */
export function endBadge(thick: number, count: number) {
  const size = Math.max(12, Math.round(thick * 0.46));
  return {
    icon: Math.max(8, Math.round(thick * 0.4)),
    size,
    font: Math.max(8, Math.round(size * 0.68)),
    label: count > 99 ? "99+" : String(count),
    /** The badge's centre, from the end's top-left corner. */
    x: thick * 0.85,
    y: thick * 0.15,
  };
}

/** The ends of the dock (`strip`) on `edge`, each a circle: the head before its first mark,
 * the tail after its last, and past each of them the held end and the
 * clipboard's, or in its place while it is empty. Where the screen has no
 * room on one side, they all go to the other: the head outward of the tail
 * before the dock, and before it after the dock. In notch mode they
 * sit inside the notch, which grows sideways (`wings`) for the ones that
 * show, when its bubbles merge; otherwise each is a bubble of its own
 * beside the notch's shoulders. */
export function dockEnds(
  strip: HUDRect,
  edge: HUDEdge,
  config: Pick<HUDConfig, "mode" | "simpleSize"> &
    Partial<Pick<HUDConfig, "mergesBubbles">>,
  metrics: Pick<StripMetrics, "mark" | "padding">,
  screen: { width: number; height: number },
  counts: { head: number; tail: number; clip?: number; held?: number },
): DockEndsGeometry {
  const notch = config.mode === "notch";
  const merged = notch && Boolean(config.mergesBubbles);
  const across = notch || edge === "top" || edge === "bottom";
  const band =
    config.mode === "simple" ? simplePanelRect(strip, edge) : { ...strip };
  // A Simple dock's circle is as thick as its row of rings with their
  // padding, which a side edge's wider panel (numbers beside the rings)
  // leaves the same.
  const thick = notch
    ? clamp(strip.height - 12, 18, 26)
    : metrics.mark +
      2 * Math.max(3, Math.round(clamp(config.simpleSize, 12, 60) * 0.18));
  // Each end is a circle as thick as the dock.
  const length = { head: thick, held: thick, tail: thick, clip: thick };
  // The circle's place across the dock: centred on the dock's own band, or
  // on a side edge's Simple panel, on its column of rings.
  const cross = across
    ? band.y + band.height / 2 - thick / 2
    : band.x + metrics.padding.left + metrics.mark / 2 - thick / 2;
  const start = across ? strip.x : strip.y;
  const end = across ? strip.x + strip.width : strip.y + strip.height;
  const limit = across ? screen.width : screen.height;
  const headShows = counts.head > 0;
  const heldShows = (counts.held ?? 0) > 0;
  const tailShows = counts.tail > 0;
  const onHeadSide = (headShows ? 1 : 0) + (heldShows ? 1 : 0);
  const onTailSide = (tailShows ? 1 : 0) + ((counts.clip ?? 0) > 0 ? 1 : 0);
  const wing = (ends: number) =>
    ends ? ends * thick + (ends - 1) * GAP + WING_PADDING * 2 : 0;
  const wings = { head: wing(onHeadSide), tail: wing(onTailSide) };
  // Apart from the notch, a bubble stands clear of its shoulder.
  const apart = (ends: number) =>
    ends ? NOTCH_SHOULDER + GAP + ends * thick + (ends - 1) * GAP : 0;
  // The head keeps its place while it is empty.
  const headRoom = Math.max(1, onHeadSide) * (thick + GAP);
  let along: Record<"head" | "tail", number>;
  if (merged) {
    along = {
      head: start - WING_PADDING - length.head,
      tail: end + WING_PADDING,
    };
  } else if (notch) {
    along = {
      head: start - NOTCH_SHOULDER - GAP - length.head,
      tail: end + NOTCH_SHOULDER + GAP,
    };
  } else if (start - headRoom < 0) {
    along = { head: end + GAP, tail: end + GAP + headRoom };
  } else if (end + GAP + length.tail > limit) {
    along = {
      tail: start - GAP - length.tail,
      head: start - GAP - length.tail - GAP - length.head,
    };
  } else {
    along = { head: start - GAP - length.head, tail: end + GAP };
  }
  // The held end goes on outward from the head, or where it would be.
  const held = !headShows
    ? along.head
    : along.head >= end
      ? along.head + thick + GAP
      : along.head - GAP - thick;
  // The clipboard's end goes on outward from the tail, or where it would be.
  const outward = along.tail >= end;
  const clip = !tailShows
    ? along.tail
    : outward
      ? along.tail + thick + GAP
      : Math.min(along.tail, along.head, heldShows ? held : along.head) -
        GAP -
        thick;
  const at: Record<EndSide, number> = { ...along, held, clip };
  const rect = (side: EndSide): HUDRect =>
    across
      ? { x: at[side], y: cross, width: length[side], height: thick }
      : { x: cross, y: at[side], width: thick, height: length[side] };
  return {
    head: rect("head"),
    held: rect("held"),
    tail: rect("tail"),
    clip: rect("clip"),
    wings: merged ? wings : { head: 0, tail: 0 },
    reach: merged
      ? wings
      : notch
        ? { head: apart(onHeadSide), tail: apart(onTailSide) }
        : { head: 0, tail: 0 },
    thick,
  };
}

/** The position along the dock where a card opened from `rect` centres. */
export function endAnchor(rect: HUDRect, edge: HUDEdge): number {
  return edge === "top" || edge === "bottom"
    ? rect.x + rect.width / 2
    : rect.y + rect.height / 2;
}

/** A rounded rect's outline as one path, from the middle of its top side,
 * clockwise, with its length: the fade ring is drawn and emptied along it. */
export function ringPath(
  width: number,
  height: number,
  inset: number,
): { d: string; length: number } {
  const x = inset,
    y = inset,
    w = Math.max(0, width - inset * 2),
    h = Math.max(0, height - inset * 2);
  const r = Math.min(w, h) / 2;
  const arc = (toX: number, toY: number) => `A${r} ${r} 0 0 1 ${toX} ${toY}`;
  const d =
    `M${x + w / 2} ${y}H${x + w - r}${arc(x + w, y + r)}V${y + h - r}` +
    `${arc(x + w - r, y + h)}H${x + r}${arc(x, y + h - r)}V${y + r}` +
    `${arc(x + r, y)}H${x + w / 2}`;
  return { d, length: 2 * (w - 2 * r) + 2 * (h - 2 * r) + 2 * Math.PI * r };
}
