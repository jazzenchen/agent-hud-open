import type { PointerEvent as ReactPointerEvent } from "react";

const INTERACTIVE =
  "a,input,textarea,select,[role=switch],button:not(.agents-grip-button)";

export interface GrabReorderOptions {
  items: readonly string[];
  source: string;
  disabled?: boolean;
  container: Element | null;
  onTarget: (id: string | null) => void;
  onDrop: (to: string) => void;
}

/** Rearranges rows with pointer capture instead of HTML5 drag-and-drop,
 * which desktop webviews intercept when native file-drop handling is active. */
export function grabReorder(
  event: Pick<
    ReactPointerEvent<HTMLElement>,
    | "currentTarget"
    | "target"
    | "isPrimary"
    | "button"
    | "pointerId"
    | "clientX"
    | "clientY"
    | "preventDefault"
  >,
  { items, source, disabled, container, onTarget, onDrop }: GrabReorderOptions,
): boolean {
  const node = event.currentTarget;
  const from = event.target as {
    closest?: (selector: string) => unknown;
  } | null;
  if (
    !from ||
    typeof from.closest !== "function" ||
    disabled ||
    !event.isPrimary ||
    event.button !== 0 ||
    items.length < 2 ||
    !container ||
    from.closest(INTERACTIVE)
  ) {
    return false;
  }
  const pointerId = event.pointerId;
  const startX = event.clientX;
  const startY = event.clientY;
  const doc = node.ownerDocument;
  const hit = (moveEvent: PointerEvent) => {
    if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < 4)
      return null;
    const row = doc
      ?.elementFromPoint(moveEvent.clientX, moveEvent.clientY)
      ?.closest<HTMLElement>("[data-reorder-item]");
    if (!row || !container.contains(row)) return null;
    const to = row.dataset.reorderItem;
    return to && to !== source && items.includes(to) ? to : null;
  };
  const onMove = (moveEvent: PointerEvent) => {
    if (moveEvent.pointerId === pointerId) onTarget(hit(moveEvent));
  };
  const onEnd = (endEvent: PointerEvent) => {
    if (endEvent.pointerId !== pointerId) return;
    const to = endEvent.type === "pointerup" ? hit(endEvent) : null;
    node.removeEventListener("pointermove", onMove);
    for (const type of [
      "pointerup",
      "pointercancel",
      "lostpointercapture",
    ] as const) {
      node.removeEventListener(type, onEnd);
    }
    if (node.hasPointerCapture?.(pointerId)) {
      node.releasePointerCapture(pointerId);
    }
    onTarget(null);
    if (to) onDrop(to);
  };
  event.preventDefault();
  node.setPointerCapture?.(pointerId);
  node.addEventListener("pointermove", onMove);
  for (const type of [
    "pointerup",
    "pointercancel",
    "lostpointercapture",
  ] as const) {
    node.addEventListener(type, onEnd);
  }
  return true;
}
