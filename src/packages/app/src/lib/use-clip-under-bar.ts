import { useEffect, useRef } from "react";

/** The nearest ancestor that scrolls up and down. */
function scroller(element: HTMLElement): HTMLElement | null {
  for (let at = element.parentElement; at; at = at.parentElement) {
    const flow = getComputedStyle(at).overflowY;
    if (flow === "auto" || flow === "scroll") return at;
  }
  return null;
}

/** For a bar that stays put while what follows it scrolls. In a see-through
 * window (the document says so) the bar has no ground to cover what passes
 * under it, so what follows the bar in its parent is cut off at the bar's
 * lower edge instead. In a window with a ground nothing is cut. */
export function useClipUnderBar<T extends HTMLElement>() {
  const bar = useRef<T>(null);
  useEffect(() => {
    const element = bar.current;
    const parent = element?.parentElement;
    if (!element || !parent) return;
    const root = document.documentElement;
    const scrolling = scroller(element);
    let frame = 0;
    const cut = () => {
      frame = 0;
      const seeThrough = root.dataset.seeThrough !== undefined;
      const edge = element.getBoundingClientRect().bottom;
      let after = false;
      for (const child of parent.children) {
        if (child === element) {
          after = true;
        } else if (after && child instanceof HTMLElement) {
          const under = seeThrough
            ? Math.ceil(edge - child.getBoundingClientRect().top)
            : 0;
          // Only the top is cut; the other sides stay open for what a card
          // draws outside its box.
          child.style.clipPath =
            under > 0 ? `inset(${under}px -100vw -100vh -100vw)` : "";
        }
      }
    };
    const soon = () => {
      frame ||= requestAnimationFrame(cut);
    };
    cut();
    scrolling?.addEventListener("scroll", soon, { passive: true });
    window.addEventListener("resize", soon);
    const sizes = new ResizeObserver(soon);
    sizes.observe(element);
    const looks = new MutationObserver(soon);
    looks.observe(root, {
      attributes: true,
      attributeFilter: ["data-see-through"],
    });
    const followers = new MutationObserver(soon);
    followers.observe(parent, { childList: true });
    return () => {
      cancelAnimationFrame(frame);
      scrolling?.removeEventListener("scroll", soon);
      window.removeEventListener("resize", soon);
      sizes.disconnect();
      looks.disconnect();
      followers.disconnect();
      for (const child of parent.children)
        if (child instanceof HTMLElement) child.style.clipPath = "";
    };
  }, []);
  return bar;
}
