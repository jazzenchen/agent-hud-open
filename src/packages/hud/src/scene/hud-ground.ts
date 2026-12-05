import type { HUDConfig } from "../model";

/** The HUD's ground: its fill, and the outline and shadow that belong to it.
 * Transparency runs it from opaque (`alpha` 1) to fully clear, the outline
 * and shadow fading with it; logos, bots and text are drawn over it at full
 * strength. */
export function hudGround(light: boolean, alpha: number) {
  return {
    fill: light ? `rgba(245,245,247,${alpha})` : `rgba(0,0,0,${alpha})`,
    outline: light
      ? `rgba(0,0,0,${0.106 * alpha})`
      : `rgba(255,255,255,${0.075 * alpha})`,
    shadow: `0 9px 30px rgba(0,0,0,${0.133 * alpha})`,
  };
}

/** The ground of a Simple dock (its row of marks, its ends): its own
 * transparency. Elsewhere, the look's. */
export function dockTransparency(
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency">,
) {
  return config.mode === "simple"
    ? config.dockTransparency
    : config.solidTransparency;
}

export function dockGround(
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency">,
  light: boolean,
) {
  return hudGround(light, 1 - dockTransparency(config));
}

/** A piece's fill where glass can go behind it: solid until it does, then
 * the transparency's own; without glass, the transparency's own throughout. */
export function glassFill(
  light: boolean,
  transparency: number,
  glass: boolean,
  glassed: boolean,
) {
  return hudGround(light, glass && !glassed ? 1 : 1 - transparency).fill;
}
