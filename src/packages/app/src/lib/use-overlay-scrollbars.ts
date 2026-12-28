import { useEffect } from "react";

const SHOWN_FOR = 900;
const INSET = 2;
const WIDTH = 6;
const SHORTEST = 28;
const EDGE_REVEAL = 20;

interface Thumb {
  node: HTMLDivElement;
  timer: number;
  held: boolean;
}

/**
 * Scroll bars that take no room and show while their area scrolls or when the
 * pointer approaches its right edge, whatever pointer is attached and on every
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

    const hide = (thumb: Thumb) => {
      thumb.node.style.opacity = "0";
      delete thumb.node.dataset.visible;
    };

    const place = (area: HTMLElement, thumb: Thumb) => {
      const size = measure(area);
      if (!size || !area.isConnected) {
        hide(thumb);
        return;
      }
      const rect = area.getBoundingClientRect();
      const left = rect.left + area.clientLeft + area.clientWidth - WIDTH - 3;
      const top = rect.top + area.clientTop + INSET + size.offset;
      thumb.node.style.height = `${size.length}px`;
      thumb.node.style.transform = `translate(${left}px, ${top}px)`;
      thumb.node.style.opacity = "1";
      thumb.node.dataset.visible = "";
    };

    const fadeLater = (area: HTMLElement, thumb: Thumb) => {
      window.clearTimeout(thumb.timer);
      thumb.timer = window.setTimeout(() => {
        if (thumb.held) return;
        hide(thumb);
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

    const show = (area: HTMLElement) => {
      const thumb = thumbFor(area);
      place(area, thumb);
      fadeLater(area, thumb);
    };

    const scrolled = (event: Event) => {
      const area = event.target;
      if (!(area instanceof HTMLElement) || !root.contains(area)) return;
      show(area);
    };

    const moved = (event: PointerEvent) => {
      if (event.pointerType === "touch") return;
      let cursor: HTMLElement | null =
        event.target instanceof HTMLElement ? event.target : null;
      while (cursor && root.contains(cursor)) {
        if (
          cursor.clientHeight > 0 &&
          cursor.scrollHeight > cursor.clientHeight + 1
        ) {
          const rect = cursor.getBoundingClientRect();
          const right = rect.left + cursor.clientLeft + cursor.clientWidth;
          if (
            event.clientX >= right - EDGE_REVEAL &&
            event.clientX <= right &&
            /(auto|scroll|overlay)/.test(getComputedStyle(cursor).overflowY)
          ) {
            show(cursor);
            return;
          }
        }
        cursor = cursor.parentElement;
      }
    };

    root.addEventListener("scroll", scrolled, { capture: true, passive: true });
    root.addEventListener("pointermove", moved, { passive: true });
    return () => {
      root.removeEventListener("scroll", scrolled, { capture: true });
      root.removeEventListener("pointermove", moved);
      for (const thumb of thumbs.values()) {
        window.clearTimeout(thumb.timer);
        thumb.node.remove();
      }
      thumbs.clear();
    };
  }, [root]);
}
