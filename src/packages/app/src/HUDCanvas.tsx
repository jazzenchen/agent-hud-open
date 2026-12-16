import type { MouseEventHandler, ReactNode } from "react";
import type { HUDEdge } from "@agent-hud/hud/model";
import type { NativeHUDGeometry } from "./lib/use-hud-geometry";
import { useHUDDepth } from "./lib/use-hud-depth";

/** The HUD laid out on its whole canvas, held against its edge. The window
 * may show only the part next to the edge (`useHUDDepth`); a window that
 * grows or shrinks never moves what is drawn against the edge. */
export function HUDCanvas({
  geometry,
  zoom,
  edge,
  onContextMenu,
  children,
}: {
  /** In CSS pixels; `zoom` host points to each (`hud-units`). */
  geometry: NativeHUDGeometry | null;
  zoom: number;
  edge: HUDEdge;
  onContextMenu?: MouseEventHandler<HTMLDivElement>;
  children: ReactNode;
}) {
  useHUDDepth(edge, Boolean(geometry?.followsDepth), zoom);
  if (!geometry) return <>{children}</>;
  return (
    <div
      className="hud-canvas"
      onContextMenu={onContextMenu}
      style={{
        position: "fixed",
        width: geometry.canvas.width,
        height: geometry.canvas.height,
        ...(edge === "bottom" ? { bottom: 0 } : { top: 0 }),
        ...(edge === "right" ? { right: 0 } : { left: 0 }),
      }}
    >
      {children}
    </div>
  );
}
