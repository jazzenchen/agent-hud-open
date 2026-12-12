import { windowReading } from "./held-reading.ts";
import { isPointsShareQuota } from "./points-share.ts";
import { shownRows } from "./quota-rows.ts";
import type { HUDConfig, HUDVendor } from "./model.ts";

/** Whether a screen's numbers follow its shortest window: only where Settings
 * offers the switch, a Simple dock that writes numbers (HUDSection.tsx). */
export function followsShortestWindow(
  config: Pick<
    HUDConfig,
    "mode" | "simpleStyle" | "showsNumbers" | "shortestWindowFirst"
  >,
): boolean {
  return (
    config.shortestWindowFirst &&
    config.mode === "simple" &&
    (config.simpleStyle === "numbers" || config.showsNumbers)
  );
}

/** An agent whose number and level follow the windows the panel shows. */
export function withShownWindows(
  vendor: HUDVendor,
  config: HUDConfig,
  now: number,
): HUDVendor {
  if (vendor.quotas.some(isPointsShareQuota)) return vendor;
  const shown = shownRows(vendor.quotas, config.panelLayout);
  const shortestFirst = followsShortestWindow(config);
  return shown.length === vendor.quotas.length && !shortestFirst
    ? vendor
    : { ...vendor, ...windowReading(shown, now, shortestFirst) };
}
