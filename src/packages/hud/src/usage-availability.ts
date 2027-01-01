// What a client did and did not report about a session's tokens, and whether
// any of them work now. Clients Agent HUD knows only from their hooks (TRAE,
// TRAE CN and every other hook-only agent) keep their conversations to
// themselves: Core sends such a row `usageStatus: "unavailable"` and its zero
// tokens are a wire sentinel, never a measurement (`hook_events.rs`
// `extra_sessions`). Kept free of the UI so the tests can run it.
import type { Session, StatisticsCoverage } from "@agent-hud/protocol";

/** A session row: its counted tokens, and the note Core puts on a client it
 * cannot meter. */
export type MeteredSession = {
  tokens: number;
  usageStatus?: string;
  source?: string;
};

/** TRAE CN can supply measured turns after its hook reported no usage. */
export function usageUnavailable(session: MeteredSession): boolean {
  if (session.usageStatus !== "unavailable") return false;
  return session.source !== "trae-cn" || !(session.tokens > 0);
}

/** The tokens a row may write: null where its client reports none, so a
 * panel says "no data" instead of a zero nobody measured. */
export function knownTokens(session: MeteredSession): number | null {
  return usageUnavailable(session) ? null : session.tokens;
}

/** How many of these sessions work now: the same running state the dock's
 * marks count, said in the panel's sessions heading. */
export function runningSessions(
  sessions: readonly Pick<Session, "state">[],
): number {
  return sessions.filter((session) => session.state === "running").length;
}

/** Whether the ledger measured anything in a range. A total of zero with
 * nothing observed and a coverage notice saying facts are missing is
 * unknown, not zero; a zero from a client the ledger does read stays zero. */
export function ledgerKnown(
  coverage: Pick<StatisticsCoverage, "state" | "observedFrom" | "notice">,
  totalTokens: number,
): boolean {
  if (totalTokens > 0 || coverage.observedFrom) return true;
  return coverage.state !== "unavailable" && !coverage.notice;
}
