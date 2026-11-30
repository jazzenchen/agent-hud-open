import { useLayoutEffect, useRef, useState } from "react";
import { shownBodyHeight } from "./shown-height";

/** Follows the natural height of the usage panel on show and hands it to
 * `onHeight` (null when there is none to give: another body, the width still
 * growing, or the panel gone). Returns the ref for the panel's padded body.
 *
 * The hidden measuring copy gives the panel its height as it opens; once the
 * panel shows at its final width, what it shows decides. A copy that drew
 * something else than the panel on show (other data, another moment) can
 * leave the panel short, its last lines behind the footer (Open #116). */
export function useShownHeight(
  width: number,
  onHeight: ((height: number | null) => void) | undefined,
) {
  const [body, setBody] = useState<HTMLElement | null>(null);
  const handOn = useRef(onHeight);
  handOn.current = onHeight;
  const expected = useRef(width);
  expected.current = width;
  const recheck = useRef<() => void>(() => {});
  useLayoutEffect(() => {
    if (!body) return;
    const sizes = new Map<Element, DOMRectReadOnly>();
    let scroll: Element | null = null;
    let sections: Element | null = null;
    let sent: number | null | undefined;
    const send = (height: number | null) => {
      if (height === sent) return;
      sent = height;
      handOn.current?.(height);
    };
    const follow = (current: Element | null, next: Element | null) => {
      if (current === next) return current;
      if (current) {
        observer.unobserve(current);
        sizes.delete(current);
      }
      if (next) observer.observe(next);
      return next;
    };
    const check = () => {
      // The usage panel's middle, found again as the body changes.
      scroll = follow(scroll, body.querySelector("[data-hud-natural-scroll]"));
      sections = follow(sections, scroll?.firstElementChild ?? null);
      const own = sizes.get(body);
      if (!own) return;
      if (!scroll || !sections) return send(null);
      const middle = sizes.get(scroll);
      const shown = sizes.get(sections);
      // Their first sizes are on the way.
      if (!middle || !shown) return;
      const height = shownBodyHeight(
        {
          body: { width: own.width, height: own.height },
          scroll: middle.height,
          sections: shown.height,
        },
        expected.current,
      );
      send(height === null ? null : Math.ceil(height));
    };
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) sizes.set(entry.target, entry.contentRect);
      check();
    });
    observer.observe(body);
    recheck.current = check;
    return () => {
      recheck.current = () => {};
      observer.disconnect();
      send(null);
    };
  }, [body]);
  useLayoutEffect(() => recheck.current(), [width]);
  return setBody;
}
