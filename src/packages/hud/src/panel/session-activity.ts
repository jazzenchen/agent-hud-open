import type { Session, SourcePreferences } from "@agent-hud/protocol";

export function activityOf(
  session: Session,
  prefs: Record<string, SourcePreferences> | undefined,
  live: boolean | undefined,
) {
  return (prefs?.[session.clientId ?? session.source]?.live ?? live !== false)
    ? session.hookActivity
    : undefined;
}

// A child can be blocked while its siblings continue working.
export function hasActivity(
  activity: Session["hookActivity"],
  state: "running" | "waiting",
) {
  return (
    activity?.state === state ||
    !!activity?.children.some((child) => child.state === state)
  );
}

export const sessionKey = (s: Session) => s.source + "\0" + s.id;

// A long task may be outside the recent page. Keep history order otherwise.
export function panelSessions(
  recent: Session[],
  matching: Session[],
  limit: number,
  prefs: Record<string, SourcePreferences> | undefined,
  live: boolean | undefined,
) {
  const active = matching.filter((s) => activityOf(s, prefs, live));
  const keys = new Set(active.map(sessionKey));
  return [...active, ...recent.filter((s) => !keys.has(sessionKey(s)))].slice(
    0,
    limit,
  );
}
