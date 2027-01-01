import { test } from "node:test";
import assert from "node:assert/strict";
import { quota } from "@agent-hud/protocol/test-fixtures";
import { en, zh } from "./catalogs.ts";
import type { Quota } from "@agent-hud/protocol";
import { quotaMetric } from "../src/quota-metrics.ts";

// The person's screenshot: TRAE CN's Credits window, a month long, resetting
// 2027-01-20T15:42:08Z — "下下下周三 23:42" read as a weekday three weeks out.
const beijing = {
  ...zh,
  calendar: { ...zh.calendar, timeZone: "Asia/Shanghai" },
};
const beijingEn = {
  ...en,
  calendar: { ...en.calendar, timeZone: "Asia/Shanghai" },
};
const now = Date.parse("2026-12-31T04:00:00Z");

function row(extra: Partial<Quota> = {}): Quota {
  return quota({
    name: "Credits",
    usedPercent: 54,
    resetAt: "2027-01-20T15:42:08+00:00",
    windowKind: "month",
    windowDurationSeconds: 2_678_400,
    ...extra,
  });
}

const detail = (
  quotaRow: Quota,
  settings: import("@agent-hud/ui/format").FormatSettings = beijing,
) => quotaMetric(quotaRow, "quota", now, settings).detail;

test("a month's reset is the local calendar day, not a weekday three weeks out", () => {
  assert.equal(detail(row()), "1月20日");
  // No time, no weekday, no year: only the month and day.
  assert.ok(!detail(row()).includes(":"));
  assert.ok(!detail(row()).includes("周"));
  assert.ok(!/年/.test(detail(row())));
});

test("the day is the local one, across the new year in Beijing", () => {
  // 2026-12-31T16:00Z is already 2027-01-01 00:00 in Beijing.
  const near = row({ resetAt: "2026-12-31T16:00:00+00:00" });
  assert.equal(detail(near), "1月1日");
  assert.equal(
    detail(near, { ...zh, calendar: { ...zh.calendar, timeZone: "UTC" } }),
    "12月31日",
  );
});

test("the same day is written the language's way", () => {
  assert.equal(detail(row(), beijingEn), "Jan 20");
});

test("the whole percentage stays a rounded integer", () => {
  const reading = quotaMetric(
    row({ usedPercent: 53.6 }),
    "quota",
    now,
    beijing,
  );
  assert.equal(reading.value, "54%");
  assert.equal(
    quotaMetric(row({ usedPercent: 54 }), "quota", now, beijing).value,
    "54%",
  );
});

test("five-hour and weekly windows keep their countdown and weekday", () => {
  const fiveHours = row({
    windowKind: "fiveHours",
    windowDurationSeconds: 18_000,
    resetAt: "2026-12-31T06:30:00+00:00",
  });
  assert.match(detail(fiveHours), /^2h 30m$/);
  const week = row({
    windowKind: "week",
    windowDurationSeconds: 604_800,
    resetAt: "2027-01-05T15:42:08+00:00",
  });
  assert.equal(detail(week), "下周二 23:42");
});

test("no reset and a passed reset keep their own words", () => {
  assert.equal(detail(row({ resetAt: null })), "—");
  assert.equal(
    detail(row({ resetAt: "2026-12-30T00:00:00+00:00" })),
    "等待更新",
  );
});
