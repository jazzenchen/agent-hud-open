import { useEffect, useState } from "react";
import type {
  HUDDragStartArgs,
  HUDNativePointer,
} from "@agent-hud/hud/HUDScene";
import type { NativeHUDGeometry } from "./use-hud-geometry";

/** How many of the host's points one of the page's CSS pixels covers.
 *
 * The host places the HUD and reads the pointer in points: the screen's
 * pixels over its display scale. WebView2 also draws the page at Windows'
 * text size (Settings → Accessibility → Text size), so at display scale 100%
 * and text 125% a CSS pixel is 1.25 points (agent-hud-open #189). Wherever the
 * two agree this is exactly 1. On macOS the host works in global points,
 * which a WebView never scales, so it is 1 there by definition. */
export function pageZoom(
  devicePixelRatio: number,
  geometry: Pick<NativeHUDGeometry, "scaleFactor" | "coordinateSpace">,
): number {
  if (geometry.coordinateSpace === "global-logical-top-left") return 1;
  const zoom = devicePixelRatio / geometry.scaleFactor;
  if (!Number.isFinite(zoom) || zoom <= 0 || Math.abs(zoom - 1) < 1e-3)
    return 1;
  return zoom;
}

type Rect = { x: number; y: number; width: number; height: number };
const mapRect = <T extends Rect>(
  rect: T,
  map: (value: number) => number,
): T => ({
  ...rect,
  x: map(rect.x),
  y: map(rect.y),
  width: map(rect.width),
  height: map(rect.height),
});

/** The host's measurements in the page's CSS pixels. */
export function geometryToPage(
  geometry: NativeHUDGeometry,
  zoom: number,
): NativeHUDGeometry {
  if (zoom === 1) return geometry;
  const page = (value: number) => value / zoom;
  return {
    ...geometry,
    screen: mapRect(geometry.screen, page),
    menuBarHeight: page(geometry.menuBarHeight),
    notch: geometry.notch && mapRect(geometry.notch, page),
    canvas: mapRect(geometry.canvas, page),
    notchInViewport:
      geometry.notchInViewport && mapRect(geometry.notchInViewport, page),
  };
}

/** The host's pointer, in the canvas's CSS pixels. */
export function pointerToPage<T extends HUDNativePointer>(
  pointer: T,
  zoom: number,
): T {
  if (zoom === 1 || !pointer.point) return pointer;
  return {
    ...pointer,
    point: { x: pointer.point.x / zoom, y: pointer.point.y / zoom },
  };
}

/** A rectangle the page measured, in the host's points. */
export const rectToHost = <T extends Rect>(rect: T, zoom: number): T =>
  zoom === 1 ? rect : mapRect(rect, (value) => value * zoom);

/** A drag's pickup, in the host's points. */
export function dragToHost(
  args: HUDDragStartArgs,
  zoom: number,
): HUDDragStartArgs {
  if (zoom === 1) return args;
  return {
    ...args,
    strip: rectToHost(args.strip, zoom),
    pointer: { x: args.pointer.x * zoom, y: args.pointer.y * zoom },
    runs: {
      horizontal: args.runs.horizontal * zoom,
      vertical: args.runs.vertical * zoom,
    },
  };
}

/** The page's zoom against `geometry`, read again whenever the page's pixel
 * ratio changes (text size or display scale changed, or another screen). */
export function useHUDZoom(
  geometry: Pick<NativeHUDGeometry, "scaleFactor" | "coordinateSpace"> | null,
): number {
  const [ratio, setRatio] = useState(() =>
    typeof window === "undefined" ? 1 : window.devicePixelRatio || 1,
  );
  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    let query: MediaQueryList | null = null;
    const watch = () => {
      query?.removeEventListener("change", watch);
      const now = window.devicePixelRatio || 1;
      setRatio(now);
      // A resolution query matches one ratio only: listen again at the new one.
      query = window.matchMedia(`(resolution: ${now}dppx)`);
      query.addEventListener("change", watch);
    };
    watch();
    return () => query?.removeEventListener("change", watch);
  }, []);
  return geometry ? pageZoom(ratio, geometry) : 1;
}

/** Where the notch is in the canvas: the real one, or on a screen without
 * one a 200-point stand-in centred on the screen's top. The stand-in hangs
 * from the canvas's top when the canvas starts lower, as an X11 HUD does
 * under a top panel (XFCE's is 27 px), so the panel never covers it. */
export function notchInCanvas(
  geometry: Pick<
    NativeHUDGeometry,
    "notchInViewport" | "screen" | "canvas" | "menuBarHeight"
  >,
): Rect {
  if (geometry.notchInViewport) return geometry.notchInViewport;
  const { screen, canvas } = geometry;
  const width = 200;
  return {
    x: screen.x + (screen.width - width) / 2 - canvas.x,
    y: Math.max(screen.y, canvas.y) - canvas.y,
    width,
    height: geometry.menuBarHeight,
  };
}
