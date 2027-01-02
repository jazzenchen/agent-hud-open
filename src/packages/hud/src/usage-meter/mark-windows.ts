/* The windows a Simple mark draws round and beside its logo: those of one
 * account, as the panel shows them. */
import type { PanelLayout, Quota } from "@agent-hud/protocol";
import { quotaPercent, type QuotaDisplay } from "@agent-hud/ui/format";
import { statusColor } from "../mark-colors.ts";
import { liveWindow, resetPassed } from "../held-reading.ts";
import { blockRows, quotaAccountKey, shownRows } from "../quota-rows.ts";
import { MAX_USAGE_ITEMS } from "./arcs.ts";

/** One item a ring or bar draws: its share from 0 to 100, and the colour of its level. */
export interface RingItem {
  percent: number | null;
  color: string;
}

/** An item's share as drawn: 0 to 100, and 0 without one. */
export const itemShare = (percent: number | null) =>
  percent == null || !Number.isFinite(percent)
    ? 0
    : Math.max(0, Math.min(100, percent));

/** The windows a Simple mark draws, in the panel's order: those the panel
 * shows of the account that holds the agent's tightest window (its last
 * reading's, while every window waits on a failed read), at most four. An
 * agent with no window, such as one billed by balance alone, draws none. */
export function markWindows(
  vendor: { quotas: readonly Quota[] },
  layout?: PanelLayout,
  now = Date.now(),
  hideExhausted = false,
): Quota[] {
  const shown = shownRows(vendor.quotas, layout);
  if (!shown.length) return [];
  const live = shown.filter((q) => liveWindow(q, now));
  const pool = live.length
    ? live
    : shown.filter((q) => q.usedPercent != null && !resetPassed(q, now));
  const tightest = pool.reduce<Quota | undefined>(
    (a, b) => (!a || b.usedPercent! > a.usedPercent! ? b : a),
    undefined,
  );
  const account = quotaAccountKey(tightest ?? shown[0]);
  const rows = shown.filter((q) => quotaAccountKey(q) === account);
  const ordered = blockRows(rows, layout?.blocks?.[rows[0].vendor]);
  // Pick the account and respect its hidden rows first. Filter before the
  // four-item cap so a fifth, still usable window can take a spent one's place.
  // An unknown, stale or past-reset reading cannot establish exhaustion.
  if (hideExhausted) {
    const current = (q: Quota) =>
      liveWindow(q, now) && Number.isFinite(q.usedPercent);
    if (
      ordered.some(
        (q) => current(q) && q.usedPercent! >= 0 && q.usedPercent! < 100,
      )
    ) {
      return ordered
        .filter((q) => !current(q) || q.usedPercent! < 100)
        .slice(0, MAX_USAGE_ITEMS);
    }
  }
  return ordered.slice(0, MAX_USAGE_ITEMS);
}

/** Each window as a ring draws it: its share as the panel shows shares, in
 * its level's colour (grey while stale); a window whose reset has passed
 * draws an empty arc. */
export function markItems(
  vendor: { quotas: readonly Quota[] },
  display: QuotaDisplay | undefined,
  layout?: PanelLayout,
  now = Date.now(),
  hideExhausted = false,
): RingItem[] {
  return markWindows(vendor, layout, now, hideExhausted).map((q) => ({
    percent: resetPassed(q, now) ? null : quotaPercent(q.usedPercent, display),
    color: statusColor(q.status),
  }));
}

/** The track under a Simple mark's arcs and bars. */
export const markTrack = (light: boolean) =>
  light ? "#0000000f" : "#ffffff1a";
