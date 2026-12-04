import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { HUDNativePointer } from "@agent-hud/hud/HUDScene";
import { pointerToPage, rectToHost } from "./hud-units.ts";

type NativePointerEvent = HUDNativePointer & { screenId: string };
const outsidePointer: HUDNativePointer = {
  inside: false,
  point: null,
  buttons: null,
  altKey: null,
  ctrlKey: null,
  metaKey: null,
  shiftKey: null,
};
/** The pointer on the guide's window beside the HUD is not on the HUD: it
 * clicks the window's buttons but never opens the panel. */
function offGuide<T extends HUDNativePointer>(pointer: T): T {
  const guide = document.querySelector(".hud-guide")?.getBoundingClientRect();
  const point = pointer.point;
  if (!pointer.inside || !point || !guide?.width) return pointer;
  const scene = document.querySelector(".hud-scene")?.getBoundingClientRect();
  const x = point.x + (scene?.left ?? 0);
  const y = point.y + (scene?.top ?? 0);
  const over =
    x >= guide.left && x <= guide.right && y >= guide.top && y <= guide.bottom;
  return over ? { ...pointer, inside: false } : pointer;
}
/** Avoids React state churn when the host reports an unchanged pointer snapshot. */
export function sameNativePointer(
  a: HUDNativePointer | undefined,
  b: HUDNativePointer | undefined,
): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.inside === b.inside &&
    (a.point?.x ?? null) === (b.point?.x ?? null) &&
    (a.point?.y ?? null) === (b.point?.y ?? null) &&
    a.buttons === b.buttons &&
    a.altKey === b.altKey &&
    a.ctrlKey === b.ctrlKey &&
    a.metaKey === b.metaKey &&
    a.shiftKey === b.shiftKey
  );
}

/** Reads declared target bounds on animated surfaces so mid-tween styles never
 * wake synchronous layout readbacks or resend intermediate regions, then scales
 * the scene-relative CSS-pixel rect into host points (`hud-units`). */
export function regionRectForElement(
  element: {
    dataset?: Record<string, string | undefined>;
    getBoundingClientRect: () => {
      x: number;
      y: number;
      width: number;
      height: number;
    };
  },
  sceneOffset: { left: number; top: number },
  zoom = 1,
) {
  const data = element.dataset;
  if (data?.targetWidth !== undefined && data.targetHeight !== undefined) {
    const x = Number(data.targetX);
    const y = Number(data.targetY);
    const width = Number(data.targetWidth);
    const height = Number(data.targetHeight);
    if (
      Number.isFinite(x) &&
      Number.isFinite(y) &&
      Number.isFinite(width) &&
      Number.isFinite(height)
    ) {
      return rectToHost({ x, y, width, height }, zoom);
    }
  }
  const rect = element.getBoundingClientRect();
  return rectToHost(
    {
      x: rect.x - sceneOffset.left,
      y: rect.y - sceneOffset.top,
      width: rect.width,
      height: rect.height,
    },
    zoom,
  );
}

/** The HUD's parts the pointer can reach: where the host takes clicks. */
const REGIONS =
  ".hud-resting-strip, .hud-rest-zone, .hud-expanded-surface, .hud-grab-surface, .hud-hover-floor, .hud-dock-end, .hud-guide";
/** A folded dock's strip keeps its place but lets clicks through: only its
 * zone at the edge takes the pointer then. */
const folded = (element: Element) =>
  Boolean(element.closest(".hud-resting-strip[data-folded]"));
/** Only outer HUD geometry wakes native reports; animated bot descendants and
 * per-frame tween styles on surfaces with static target bounds never do. */
function observeHUDContours(report: () => void) {
  const selector = `.hud-scene, ${REGIONS}`;
  let timer: ReturnType<typeof setTimeout> | null = null,
    last = 0;
  const queue = () => {
    if (timer !== null) return;
    timer = setTimeout(
      () => {
        timer = null;
        last = performance.now();
        report();
      },
      Math.max(0, 34 - (performance.now() - last)),
    );
  };
  const attributes = new MutationObserver(queue);
  const bind = () => {
    attributes.disconnect();
    for (const element of document.querySelectorAll(selector))
      attributes.observe(element, {
        attributes: true,
        attributeFilter: element.hasAttribute("data-target-width")
          ? [
              "class",
              "data-folded",
              "data-target-x",
              "data-target-y",
              "data-target-width",
              "data-target-height",
            ]
          : ["style", "class", "data-folded"],
      });
  };
  const relevant = (node: Node) =>
    node instanceof Element &&
    (node.matches(selector) || Boolean(node.querySelector(selector)));
  const tree = new MutationObserver((records) => {
    if (
      records.some((record) =>
        [...record.addedNodes, ...record.removedNodes].some(relevant),
      )
    ) {
      bind();
      queue();
    }
  });
  const root = document.getElementById("root");
  if (root) tree.observe(root, { subtree: true, childList: true });
  bind();
  return () => {
    attributes.disconnect();
    tree.disconnect();
    if (timer !== null) clearTimeout(timer);
  };
}

/** The native pointer over this screen's HUD. The HUD reports its hit regions
 * to the host, which answers each report with where the pointer is, and sends
 * every move after. Both cross in the host's points: `zoom` of them to a CSS
 * pixel (`hud-units`). */
export function useHUDPointer(screenId: string, zoom = 1) {
  const [nativePointer, setNativePointer] = useState<
    HUDNativePointer | undefined
  >(() => (isTauri() ? outsidePointer : undefined));
  const pointerRevision = useRef(0);
  const zoomRef = useRef(zoom);
  useEffect(() => {
    zoomRef.current = zoom;
  }, [zoom]);
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    setNativePointer(outsidePointer);
    const pointerSubscription = listen<NativePointerEvent>(
      "hud:pointer",
      (event) => {
        if (disposed || event.payload.screenId !== screenId) return;
        pointerRevision.current += 1;
        const next = offGuide(pointerToPage(event.payload, zoomRef.current));
        setNativePointer((prev) =>
          sameNativePointer(prev, next) ? prev : next,
        );
      },
    );
    return () => {
      disposed = true;
      void pointerSubscription.then((unlisten) => unlisten());
    };
  }, [screenId]);
  useEffect(() => {
    if (!isTauri()) return;
    let frame = 0;
    let previous = "";
    let disposed = false;
    type Region = { x: number; y: number; width: number; height: number };
    let pending: Region[] | null = null;
    let inFlight = false;
    const flush = async () => {
      if (disposed || inFlight || pending === null) return;
      const regions = pending;
      pending = null;
      inFlight = true;
      const revision = pointerRevision.current;
      try {
        const status = await invoke<{ pointer: NativePointerEvent }>(
          "hud_report_regions",
          { regions },
        );
        // The RPC covers a listener that was not installed yet. A newer event always
        // wins over its older request's readback, and only one region report is in flight.
        if (
          !disposed &&
          revision === pointerRevision.current &&
          status.pointer.screenId === screenId
        ) {
          const next = offGuide(pointerToPage(status.pointer, zoom));
          setNativePointer((prev) =>
            sameNativePointer(prev, next) ? prev : next,
          );
        }
      } catch (error) {
        previous = "";
        if (!disposed) console.error("HUD hit region update failed", error);
      } finally {
        inFlight = false;
        if (!disposed && pending !== null) void flush();
      }
    };
    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (disposed) return;
        // In the canvas's coordinates and the host's points, as the host's
        // pointer is: the window may show only the part of the canvas next
        // to the HUD's edge.
        const scene = document
          .querySelector(".hud-scene")
          ?.getBoundingClientRect();
        const sceneOffset = {
          left: scene?.left ?? 0,
          top: scene?.top ?? 0,
        };
        const regions = [...document.querySelectorAll<HTMLElement>(REGIONS)]
          .filter((element) => !folded(element))
          .map((element) => regionRectForElement(element, sceneOffset, zoom))
          .filter((rect) => rect.width > 0 && rect.height > 0);
        const serialized = JSON.stringify(regions);
        if (serialized !== previous) {
          previous = serialized;
          pending = regions;
          void flush();
        }
      });
    };
    const stopObserving = observeHUDContours(report);
    window.addEventListener("resize", report);
    report();
    return () => {
      disposed = true;
      stopObserving();
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", report);
      // Native hide/reconciliation owns input teardown. A late empty report from a
      // disposed React effect could otherwise overwrite a replacement effect's regions.
    };
  }, [screenId, zoom]);
  return nativePointer;
}
