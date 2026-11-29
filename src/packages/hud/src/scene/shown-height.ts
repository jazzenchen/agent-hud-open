/** Layout sizes of the panel on show, as a ResizeObserver reports them
 * (content boxes, untouched by the card's scale while it opens). */
export interface ShownSizes {
  /** The padded wrapper round the body: its content box is the body. */
  body: { width: number; height: number };
  /** The usage panel's scrolling middle, held to the panel's height. */
  scroll: number;
  /** The sections inside it, at their own height whatever room they get. */
  sections: number;
}

/** The natural height of the panel's body on show, or null while it cannot
 * stand for the panel: until the body has its final width (`width`, the
 * frame's), lines wrap where they won't once it has.
 *
 * The body's own height is held to the frame, which the height decides, so it
 * alone would only say back what the panel was given; the sections are not
 * held, and what of them the scrolling middle hides is added back. */
export function shownBodyHeight(
  sizes: ShownSizes,
  width: number,
): number | null {
  if (Math.abs(sizes.body.width - width) >= 0.5) return null;
  return sizes.body.height + Math.max(0, sizes.sections - sizes.scroll);
}
