/* A surface's own colour, and the panel's background image, shared by the
 * live hover panel (`HUDExpandedSurface`), the resting dock (`HUDMarkStrip`)
 * and offscreen pictures (`HUDPicture`). */
import { useEffect, useState } from "react";
import type { HUDSurface, PanelSurface } from "@agent-hud/protocol";
import { usePanelServices } from "../PanelContext";
import { colorWithOpacity, surfaceColor } from "../scene/hud-ground";
export {
  colorWithOpacity,
  isHexColor,
  surfaceColor,
  surfaceGlass,
  surfaceLight,
} from "../scene/hud-ground";

/** A surface's own colour as its ground, as see-through as `alpha` (1 less
 * its transparency) lets it be: none unless its style is a colour. */
export function customSurfaceFill(
  surface: HUDSurface | undefined,
  alpha = 1,
): string | null {
  const color = surfaceColor(surface);
  return color ? colorWithOpacity(color, alpha) : null;
}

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

/** The panel's background image, under its content. */
export function PanelBackdrop({
  style,
  clipPath,
  borderRadius,
}: {
  style: PanelSurface | undefined;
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
  const color = surfaceColor(style);
  const tint = color ? colorWithOpacity(color, 0.28) : undefined;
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
