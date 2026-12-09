import { useEffect } from "react";

const SHOWN_FOR = 900;
const INSET = 2;
const WIDTH = 6;
const SHORTEST = 28;

interface Thumb {
  node: HTMLDivElement;
  timer: number;
  held: boolean;
}

/**
 * Scroll bars that take no room and show only while their area scrolls, as
 * macOS draws them with a trackpad, whatever pointer is attached and on every
 * system. The areas under `root` draw no bar of their own (global.css,
 * `.overlay-scrollbars`); this lays a thumb over the right edge of whichever
 * one scrolls, fades it out a moment after it stops, and lets it be dragged.
 * The thumb sits on the page, fixed, so it never moves the layout.
 */
export function useOverlayScrollbars(root: HTMLElement | null) {
  useEffect(() => {
    if (!root) return;
    const thumbs = new Map<HTMLElement, Thumb>();

    const measure = (area: HTMLElement) => {
      const { scrollTop, scrollHeight, clientHeight } = area;
      const travel = scrollHeight - clientHeight;
      if (travel <= 1) return null;
      const track = clientHeight - INSET * 2;
      const length = Math.max(SHORTEST, (track * clientHeight) / scrollHeight);
      const room = track - length;
      return { travel, length, room, offset: (room * scrollTop) / travel };
    };

    const place = (area: HTMLElement, thumb: Thumb) => {
      const size = measure(area);
      if (!size || !area.isConnected) {
        thumb.node.style.opacity = "0";
        return;
      }
      const rect = area.getBoundingClientRect();
      const left = rect.left + area.clientLeft + area.clientWidth - WIDTH - 3;
      const top = rect.top + area.clientTop + INSET + size.offset;
      thumb.node.style.height = `${size.length}px`;
      thumb.node.style.transform = `translate(${left}px, ${top}px)`;
      thumb.node.style.opacity = "1";
    };

    const fadeLater = (area: HTMLElement, thumb: Thumb) => {
      window.clearTimeout(thumb.timer);
      thumb.timer = window.setTimeout(() => {
        if (thumb.held) return;
        thumb.node.style.opacity = "0";
        if (!area.isConnected) {
          thumb.node.remove();
          thumbs.delete(area);
        }
      }, SHOWN_FOR);
    };

    const thumbFor = (area: HTMLElement) => {
      const known = thumbs.get(area);
      if (known) return known;
      const node = document.createElement("div");
      node.className = "overlay-scrollbar-thumb";
      node.setAttribute("aria-hidden", "true");
      const thumb: Thumb = { node, timer: 0, held: false };
      node.addEventListener("pointerenter", () => {
        thumb.held = true;
        window.clearTimeout(thumb.timer);
      });
      node.addEventListener("pointerleave", () => {
        thumb.held = false;
        fadeLater(area, thumb);
      });
      node.addEventListener("pointerdown", (event) => {
        const size = measure(area);
        if (!size || size.room <= 0) return;
        event.preventDefault();
        node.setPointerCapture(event.pointerId);
        node.dataset.dragging = "";
        const startY = event.clientY;
        const startTop = area.scrollTop;
        const ratio = size.travel / size.room;
        const move = (next: PointerEvent) => {
          area.scrollTop = startTop + (next.clientY - startY) * ratio;
        };
        const end = () => {
          delete node.dataset.dragging;
          node.removeEventListener("pointermove", move);
          node.removeEventListener("pointerup", end);
          node.removeEventListener("pointercancel", end);
          fadeLater(area, thumb);
        };
        node.addEventListener("pointermove", move);
        node.addEventListener("pointerup", end);
        node.addEventListener("pointercancel", end);
      });
      document.body.append(node);
      thumbs.set(area, thumb);
      return thumb;
    };

    const scrolled = (event: Event) => {
      const area = event.target;
      if (!(area instanceof HTMLElement) || !root.contains(area)) return;
      const thumb = thumbFor(area);
      place(area, thumb);
      fadeLater(area, thumb);
    };

    root.addEventListener("scroll", scrolled, { capture: true, passive: true });
    return () => {
      root.removeEventListener("scroll", scrolled, { capture: true });
      for (const thumb of thumbs.values()) {
        window.clearTimeout(thumb.timer);
        thumb.node.remove();
      }
      thumbs.clear();
    };
  }, [root]);
}
