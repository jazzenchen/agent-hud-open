// How round the HUD's and the panel's corners are: each look's own
// (`cornerRadius`), else the shapes the HUD always had.
import { HUD_METRICS } from "./hud-metrics.ts";
import type { HUDConfig } from "./model.ts";

/** The most a look may round the HUD's or the panel's corners, in points. */
export const CORNER_RADIUS_MAX = 60;

const within = (n: number, lo: number, hi: number) =>
  Math.max(lo, Math.min(hi, n));

/** The corners of a Floating dock (and of a notch dragged out, see
 * notchTabRadius): its look's own (`hudSurface.cornerRadius`), else as its
 * Size gives them. stripMetrics keeps them to fully round. */
export function dockCornerRadius(
  config: Pick<HUDConfig, "simpleSize"> &
    Partial<Pick<HUDConfig, "hudSurface">>,
): number {
  const own = config.hudSurface?.cornerRadius;
  return typeof own === "number"
    ? within(own, 0, CORNER_RADIUS_MAX)
    : Math.round(within(config.simpleSize, 12, 60) * 0.73);
}

/** The open panel's corners, in either mode: its look's own
 * (`panelSurface.cornerRadius`), else HUD_METRICS.panelRadius. */
export function panelCornerRadius(
  config: Partial<Pick<HUDConfig, "panelSurface">>,
): number {
  const own = config.panelSurface?.cornerRadius;
  return typeof own === "number"
    ? within(own, 0, CORNER_RADIUS_MAX)
    : HUD_METRICS.panelRadius;
}
