import { test } from "node:test";
import assert from "node:assert/strict";
import type { QuotaHistoryWindow } from "@agent-hud/protocol";
import { quotaDays } from "../src/statistics/dashboard/quota-days.ts";

const day = 86_400_000;
const first = new Date(2026, 10, 2).getTime();
const at = (days: number, hours = 0) => first + days * day + hours * 3_600_000;

const window = (
  seconds: number,
  extra: Partial<QuotaHistoryWindow>,
): QuotaHistoryWindow => ({
  id: "w",
  vendor: "claude",
  name: "Weekly",
  windowDurationSeconds: seconds,
  resetAt: null,
  segments: [],
  resets: [],
  ...extra,
});

test("a weekly window's day is what it used that day, and how full it stood", () => {
  const days = quotaDays(
    window(604_800, {
      segments: [
        [
          [at(0, 0), 10],
          [at(0, 12), 30],
          [at(1, 12), 50],
          [at(2, 6), 55],
        ],
      ],
    }),
    first,
    4,
  );
  const round = (value: number | null) =>
    value === null ? null : Math.round(value * 100) / 100;
  // At midnight the line between 30% (noon) and 50% (next noon) stands at 40%.
  assert.equal(days[0].value, 40 - 10);
  assert.equal(days[0].level, 40);
  assert.equal(round(days[1].value), round(50 + 5 * (12 / 18) - 40));
  assert.equal(round(days[2].value), round(55 - (50 + 5 * (12 / 18))));
  assert.equal(days[2].level, 55);
  assert.equal(days[3].value, null, "nothing read");
});

test("a run that opens a cycle counts its first reading as spent since the reset", () => {
  const reset = at(1, 2);
  const days = quotaDays(
    window(604_800, {
      resets: [reset],
      segments: [
        [
          [at(0, 0), 80],
          [at(1, 1), 90],
        ],
        [
          [at(1, 3), 4],
          [at(1, 20), 10],
        ],
      ],
    }),
    first,
    2,
  );
  assert.deepEqual(days[1].resets, [reset]);
  assert.equal(Math.round((days[1].value ?? 0) * 10) / 10, 0.4 + 4 + 6);
  assert.equal(days[1].level, 90, "the fuller of the day's two cycles");
});

test("only the first run after each reset counts its opening reading", () => {
  const days = quotaDays(
    window(86_400, {
      resets: [at(0, 9), at(1, 9)],
      segments: [
        [[at(0, 10), 12]],
        [
          [at(0, 14), 13],
          [at(0, 18), 20],
        ],
        [[at(1, 8), 21]],
        [[at(1, 10), 5]],
      ],
    }),
    first,
    2,
  );
  assert.equal(days[0].value, 12 + (20 - 13));
  assert.equal(days[1].value, 5);
  assert.equal(days[1].level, 21);
});

test("a five-hour window's day is its highest reading, and the cycles that ran out", () => {
  const days = quotaDays(
    window(18_000, {
      cycles: [
        {
          start: at(0, 1),
          end: at(0, 6),
          used: 40,
          readings: 3,
          current: false,
          partial: false,
        },
        {
          start: at(0, 8),
          end: at(0, 13),
          used: 100,
          readings: 3,
          current: false,
          partial: false,
        },
        {
          start: at(1, 22),
          end: at(2, 3),
          used: 70,
          readings: 2,
          current: false,
          partial: false,
        },
      ],
    }),
    first,
    3,
  );
  assert.equal(days[0].value, 100);
  assert.equal(days[0].ranOut, 1);
  assert.equal(
    days[1].value,
    70,
    "a cycle across midnight counts on both days",
  );
  assert.equal(days[2].value, 70);
  assert.equal(days[2].level, 70);
});

test("a week's count includes each exhausted cycle once, even across midnight", () => {
  const overnight = {
    start: at(1, 22),
    end: at(2, 3),
    used: 100,
    readings: 2,
    current: false,
    partial: false,
  };
  const last = new Date(2027, 10, 1).getTime();
  const short = window(18_000, {
    cycles: [
      overnight,
      { ...overnight, start: at(6, 19), end: at(7), used: 95 },
      { ...overnight, start: at(7), end: at(7, 5), used: 94 },
      { ...overnight, start: last, end: last + 5 * 3_600_000, current: true },
    ],
  });
  const days = quotaDays(short, first, 7);
  assert.equal(days[1].ranOut, 1);
  assert.equal(days[2].ranOut, 1);

  const weeks = quotaDays(short, first, 365);
  assert.equal(weeks[0].ranOut, 2);
  assert.equal(weeks[0].value, 100);
  assert.equal(weeks[1].ranOut, 0);
  assert.equal(weeks[1].value, 94);
  assert.equal(weeks[2].value, null);
  assert.equal(weeks.length, 53);
  assert.equal(weeks[52].start, last);
  assert.equal(weeks[52].end, new Date(2027, 10, 2).getTime());
  assert.equal(weeks[52].ranOut, 0);
  assert.equal(weeks[52].value, 100);
});

test("a long window's week still sums daily use across a reset", () => {
  const weeks = quotaDays(
    window(604_800, {
      resets: [at(1)],
      segments: [
        [
          [at(0), 60],
          [at(0, 20), 90],
        ],
        [[at(1, 3), 10]],
      ],
    }),
    first,
    365,
  );
  assert.equal(weeks[0].value, 40);
  assert.equal(weeks[0].level, 10);
  assert.deepEqual(weeks[0].resets, [at(1)]);
  assert.equal(weeks[1].value, null);
});
