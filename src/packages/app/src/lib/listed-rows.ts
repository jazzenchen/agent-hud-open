import type {
  Session,
  SessionsDay,
  SessionsResponse,
} from "@agent-hud/protocol";

/** One row of the Sessions list, with the day it stands under and the list
 * it was read for: enough to keep its place once the list is without it. */
export interface ListedRow {
  session: Session;
  day: SessionsDay | null;
  list: string;
}

export const rowKey = ({ source, id }: { source: string; id: string }) =>
  `${source}/${id}`;

/** The rows of a page read for `key`. Core files every session under the day
 * of its last message, in the list's order, so each day takes the next of
 * them. */
export function listedRows(
  page: (Pick<SessionsResponse, "items" | "days"> & { key: string }) | null,
): ListedRow[] {
  if (!page) return [];
  const days = page.days.flatMap((day) =>
    Array.from({ length: day.sessions }, () => day),
  );
  return page.items.map((session, at) => ({
    session,
    day: days[at] ?? null,
    list: page.key,
  }));
}

/** `rows` by their days. A day the page still has is shown as the page has
 * it now, one whose last session is leaving as it was. */
export function byDay(rows: ListedRow[], days: SessionsDay[]) {
  const groups: { day: SessionsDay; sessions: Session[] }[] = [];
  for (const { session, day } of rows) {
    if (!day) continue;
    const same = groups.find((group) => group.day.start === day.start);
    if (same) same.sessions.push(session);
    else {
      const now = days.find((each) => each.start === day.start);
      groups.push({ day: now ?? day, sessions: [session] });
    }
  }
  return groups;
}
