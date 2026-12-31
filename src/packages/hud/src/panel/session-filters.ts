import type { PanelLayout } from "@agent-hud/protocol";

/** Whether the panel's empty Sessions section says that no session matches
 * rather than that there are none yet (Open's PanelSessionRows.noneMatch):
 * only the layout's own filters, its agents and projects, leave
 * sessions out, and only when the panel has sessions to leave out. An agent's
 * own panel lists that agent's sessions; that is what it shows, not a filter.
 * - `shown`: the rows the section lists.
 * - `own`: the sessions the panel lists without the layout's filters: all of
 *   them, or in an agent's own panel that agent's. */
export function noSessionsMatch(
  layout: PanelLayout["sessions"] = {},
  focused: boolean,
  shown: number,
  own: number,
): boolean {
  const filtered = Boolean(
    (!focused && layout.agents?.length) || layout.projects?.length,
  );
  return filtered && shown === 0 && own > 0;
}

/** Maximum forward clock drift still treated as plausible current activity (matches Core). */
export const MAX_FUTURE_SKEW_MS = 60_000;

function plausibleSessionTime(
  row: { lastMessageAt?: string | null; updatedAt: string },
  nowMs: number,
): number | null {
  const parsed = Date.parse(row.lastMessageAt ?? row.updatedAt);
  if (!Number.isFinite(parsed)) return null;
  if (Number.isFinite(nowMs) && parsed > nowMs + MAX_FUTURE_SKEW_MS) {
    return null;
  }
  return parsed;
}

/** Orders first-paint snapshot fallback rows newest last-message first,
 * demoting unparseable or anomalous future timestamps (> now + 60 s) below
 * plausible sessions so UI fallback matches Core's session ordering. */
export function compareFallbackSessions(
  a: {
    id: string;
    source: string;
    lastMessageAt?: string | null;
    updatedAt: string;
  },
  b: {
    id: string;
    source: string;
    lastMessageAt?: string | null;
    updatedAt: string;
  },
  nowMs: number,
): number {
  const ta = plausibleSessionTime(a, nowMs);
  const tb = plausibleSessionTime(b, nowMs);
  if (ta !== null && tb !== null && tb !== ta) return tb - ta;
  if (ta !== null && tb === null) return -1;
  if (ta === null && tb !== null) return 1;
  const rawA = a.lastMessageAt ?? a.updatedAt;
  const rawB = b.lastMessageAt ?? b.updatedAt;
  if (rawB !== rawA) return rawB.localeCompare(rawA);
  return a.source.localeCompare(b.source) || a.id.localeCompare(b.id);
}
