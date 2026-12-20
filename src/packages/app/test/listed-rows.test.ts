// The Sessions list by its days, while a row that the list no longer has is
// still leaving it.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { SessionsDay } from "@agent-hud/protocol";
import { session } from "@agent-hud/protocol/test-fixtures";
import { Leaving } from "@agent-hud/ui/lib/leaving";
import {
  byDay,
  listedRows,
  rowKey,
  type ListedRow,
} from "../src/lib/listed-rows.ts";

const day = (start: string | null, sessions: number): SessionsDay => ({
  start,
  sessions,
  tokens: sessions,
  usage: null,
  cost: null,
  pricedCost: null,
  unpricedTokens: sessions,
  top: [],
  rest: { count: sessions, tokens: sessions },
});
const page = (ids: string, ...days: SessionsDay[]) => ({
  key: "day",
  items: [...ids].map((id) => session(id)),
  days,
});
const seen = (groups: ReturnType<typeof byDay>) =>
  groups
    .map((group) => {
      const ids = group.sessions.map(({ id }) => id).join("");
      return `${group.day.start ?? "earlier"}:${ids}/${group.day.sessions}`;
    })
    .join(" ");

test("each day takes the next of the loaded rows", () => {
  // A day whose rows are not all loaded yet has those that are.
  const days = [day("13", 2), day("12", 1), day(null, 5)];
  const first = page("abcde", ...days);
  assert.equal(
    seen(byDay(listedRows(first), days)),
    "13:ab/2 12:c/1 earlier:de/5",
  );
  assert.deepEqual(listedRows(null), []);
});

test("a row that is leaving stays under its day, also as the last of it", () => {
  const leaving = new Leaving<ListedRow>(
    (row) => rowKey(row.session),
    () => false,
    { now: () => 0, later: () => undefined },
  );
  const before = listedRows(page("abc", day("13", 2), day("12", 1)));
  leaving.start(before[0], before);
  leaving.start(before[2], before);
  const now = [day("13", 1), day("11", 1)];
  const shown = leaving.shown(listedRows(page("bd", ...now)));
  assert.equal(seen(byDay(shown, now)), "13:ab/1 12:c/1 11:d/1");
});
