/* Custom surface colour and image layer, shared by the live hover panel
 * (`HUDExpandedSurface`), Simple resting dock (`HUDMarkStrip`), offscreen
 * pictures (`HUDPicture`), and macOS Desktop Widgets (`HUDWidget`). */
import { useEffect, useState } from "react";
import type {
  HUDSurface,
  PanelLayout,
  PanelSurface,
} from "@agent-hud/protocol";
import { usePanelServices } from "../PanelContext";
export {
  resolveSurfaceAppearance,
  resolveSurfaceGlass,
} from "../scene/hud-ground";

const HEX_COLOR = /^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;

export function isHexColor(value: unknown): value is string {
  return typeof value === "string" && HEX_COLOR.test(value);
}

/** Expand #rgb/#rgba/#rrggbb/#rrggbbaa with an optional opacity multiplier. */
export function colorWithOpacity(hex: string, opacity?: number): string {
  const raw = hex.slice(1);
  let r: number,
    g: number,
    b: number,
    a = 1;
  if (raw.length === 3 || raw.length === 4) {
    r = parseInt(raw[0] + raw[0], 16);
    g = parseInt(raw[1] + raw[1], 16);
    b = parseInt(raw[2] + raw[2], 16);
    if (raw.length === 4) a = parseInt(raw[3] + raw[3], 16) / 255;
  } else {
    r = parseInt(raw.slice(0, 2), 16);
    g = parseInt(raw.slice(2, 4), 16);
    b = parseInt(raw.slice(4, 6), 16);
    if (raw.length === 8) a = parseInt(raw.slice(6, 8), 16) / 255;
  }
  const alpha =
    opacity === undefined
      ? a
      : Math.max(0, Math.min(1, a * Math.max(0, Math.min(1, opacity))));
  return `rgba(${r},${g},${b},${Number(alpha.toFixed(3))})`;
}

export type SurfaceVisual = PanelSurface | HUDSurface | PanelLayout["style"];

/** Resolved surface ground colour when `backgroundColor` is set, scaled by the
 * surface's `alpha` (1 - transparency). */
export function customSurfaceFill(
  surface: SurfaceVisual | undefined,
  alpha = 1,
): string | null {
  if (!surface || !isHexColor(surface.backgroundColor)) return null;
  const legacyOp =
    "backgroundOpacity" in surface &&
    typeof surface.backgroundOpacity === "number"
      ? surface.backgroundOpacity
      : undefined;
  const effectiveAlpha =
    legacyOp !== undefined && alpha === 1 ? legacyOp : alpha;
  return colorWithOpacity(surface.backgroundColor, effectiveAlpha);
}

/** Backward-compatible alias for panel surface ground colour. */
export const customPanelFill = customSurfaceFill;

const resolvedCache = new Map<string, string>();

/** Resolve a local path or data URI to a renderable image src. */
export function useResolvedImage(src: string | undefined): string | null {
  const services = usePanelServices();
  const immediate = !src
    ? null
    : src.startsWith("data:image/")
      ? src
      : (resolvedCache.get(src) ?? null);
  const [resolved, setResolved] = useState<string | null>(immediate);

  useEffect(() => {
    if (!src) {
      setResolved(null);
      return;
    }
    if (src.startsWith("data:image/")) {
      setResolved(src);
      return;
    }
    const cached = resolvedCache.get(src);
    if (cached) {
      setResolved(cached);
      return;
    }
    if (!services?.readImage) {
      setResolved(null);
      return;
    }
    let cancelled = false;
    void services
      .readImage(src)
      .then((url) => {
        if (!url) return;
        resolvedCache.set(src, url);
        if (resolvedCache.size > 24) {
          resolvedCache.delete(resolvedCache.keys().next().value!);
        }
        if (!cancelled) setResolved(url);
      })
      .catch(() => {
        if (!cancelled) setResolved(null);
      });
    return () => {
      cancelled = true;
    };
  }, [src, services]);

  return immediate ?? resolved;
}

/** Custom background image layer drawn behind panel or Simple dock content. */
export function PanelBackdrop({
  style,
  clipPath,
  borderRadius,
}: {
  style: SurfaceVisual | undefined;
  clipPath?: string;
  borderRadius?: number;
}) {
  const imageSrc = useResolvedImage(style?.backgroundImage);
  if (!imageSrc) return null;
  const fit =
    style?.backgroundFit === "contain" || style?.backgroundFit === "fill"
      ? style.backgroundFit
      : "cover";
  const opacity =
    typeof style?.backgroundImageOpacity === "number"
      ? Math.max(0, Math.min(1, style.backgroundImageOpacity))
      : 0.45;
  const blur =
    typeof style?.backgroundBlur === "number" && style.backgroundBlur > 0
      ? Math.min(40, style.backgroundBlur)
      : 0;
  const tint = isHexColor(style?.backgroundColor)
    ? colorWithOpacity(style.backgroundColor, 0.28)
    : undefined;
  return (
    <div
      aria-hidden="true"
      data-hud-panel-backdrop=""
      style={{
        position: "absolute",
        inset: 0,
        overflow: "hidden",
        pointerEvents: "none",
        clipPath,
        borderRadius,
        zIndex: 0,
      }}
    >
      <img
        src={imageSrc}
        alt=""
        style={{
          position: "absolute",
          inset: 0,
          width: "100%",
          height: "100%",
          objectFit: fit,
          opacity,
          filter: blur ? `blur(${blur}px)` : undefined,
          transform: blur ? "scale(1.06)" : undefined,
        }}
      />
      {tint && (
        <div
          style={{
            position: "absolute",
            inset: 0,
            background: tint,
          }}
        />
      )}
    </div>
  );
}
