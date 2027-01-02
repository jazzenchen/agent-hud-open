import { useMemo } from "react";
import type { QuotaDisplay } from "@agent-hud/ui/format";
import { stripMetrics } from "../geometry";
import type { HUDConfig, HUDVendor } from "../model";

/** The resting strip's measures, worked out again only when something they
 * depend on changes. */
export function useStripMetrics(
  config: HUDConfig,
  vendors: HUDVendor[],
  display?: QuotaDisplay,
) {
  // A snapshot may outlive a reset. All window decisions change only at
  // reset boundaries, so ordinary pointer renders can reuse the layout.
  const now = Date.now();
  let lastReset = -Infinity;
  for (const vendor of vendors) {
    for (const quota of vendor.quotas) {
      if (!quota.resetAt) continue;
      const reset = Date.parse(quota.resetAt);
      if (reset <= now && reset > lastReset) lastReset = reset;
    }
  }
  return useMemo(
    () => stripMetrics(config, vendors, display, now),
    [
      lastReset,
      vendors,
      display,
      config.mode,
      config.edge,
      config.simpleSize,
      config.simpleGapScale,
      config.ringWidth,
      config.showsNumbers,
      config.simpleStyle,
      config.hideExhaustedMeters,
      config.panelLayout,
      config.notchWidth,
      config.notchHeight,
      config.notchDocked,
      config.notchLogos,
    ],
  );
}
