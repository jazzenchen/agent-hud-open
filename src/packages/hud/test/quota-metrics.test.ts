import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { addCatalog } from "@agent-hud/ui/format";
import {
  quotaBarPercent,
  quotaMetric,
  quotaMetricAvailability,
} from "../src/quota-metrics.ts";

// The Chinese below is zh-Hans.json's.
const locales = join(import.meta.dirname, "../../protocol/locales");
for (const language of ["en", "zh-Hans"] as const)
  addCatalog(
    language,
    JSON.parse(readFileSync(join(locales, `${language}.json`), "utf8")),
  );

const now = Date.parse("2026-10-21T12:00:00Z");
const zh = {
  language: "zh-Hans" as const,
  calendar: { timeZone: "UTC", firstWeekday: 2 },
};
const en = {
  language: "en" as const,
  calendar: { timeZone: "UTC", firstWeekday: 1 },
};
const row = (extra: object) =>
  ({
    id: "w",
    vendor: "codex",
    name: "Weekly",
    usedPercent: 40,
    resetAt: "2026-10-21T15:00:00Z",
    status: "normal",
    account: null,
    ...extra,
  }) as never;

test("missing quotas read as -- whether or not the window has been observed", () => {
  assert.deepEqual(
    [
      quotaMetric(row({ usedPercent: null }), "quota", now, en).value,
      quotaMetric(row({ usedPercent: null, resetAt: null }), "quota", now, en)
        .detail,
    ],
    ["--", "—"],
  );
  assert.equal(
    quotaMetric(
      row({ usedPercent: null, observedAt: "2026-10-21T11:00:00Z" }),
      "quota",
      now,
      en,
    ).value,
    "--",
  );
  assert.deepEqual(
    [
      quotaMetric(row({}), "cost", now, zh).value,
      quotaMetric(row({}), "cost", now, zh).detail,
    ],
    ["—", "—"],
  );
});

test("a passed reset waits for its reading, and one inside a minute reads <1m", () => {
  const passed = quotaMetric(
    row({ resetAt: "2026-10-21T11:00:00Z" }),
    "quota",
    now,
    zh,
  );
  assert.equal(passed.value, "--");
  assert.equal(passed.available, false);
  assert.equal(passed.detail, "等待更新");
  const passedStale = quotaMetric(
    row({ status: "stale", resetAt: "2026-10-21T11:00:00Z" }),
    "quota",
    now,
    en,
  );
  assert.equal(passedStale.value, "--");
  assert.equal(passedStale.available, false);
  assert.match(passedStale.hint, /stale/);
  assert.equal(
    quotaMetric(row({ resetAt: "2026-10-21T12:00:30Z" }), "quota", now, en)
      .detail,
    "<1m",
  );
});

test("burn rate: sampling is the detail, a run-out before the reset is its time, replies are counted in words", () => {
  const sampling = row({
    metrics: {
      burnRatePctPerHour: null,
      outlook: { kind: "insufficient-data" },
      sampling: { elapsed: 300, required: 1800, afterReset: false },
    },
  });
  assert.deepEqual(
    [
      quotaMetric(sampling, "burn", now, zh).value,
      quotaMetric(sampling, "burn", now, zh).detail,
    ],
    ["—", "采样中"],
  );
  const runsOut = row({
    metrics: {
      burnRatePctPerHour: 12.5,
      outlook: {
        kind: "exhausts",
        beforeReset: true,
        exhaustsAt: "2026-10-21T14:10:00Z",
      },
    },
  });
  assert.deepEqual(
    [
      quotaMetric(runsOut, "burn", now, en).value,
      quotaMetric(runsOut, "burn", now, en).detail,
    ],
    ["12.5%/h", "Wed 14:10"],
  );
  const replies = row({
    metrics: {
      replyRate: { tokensPerSecond: 42.7, calls: 9, tokensOut: 1200 },
    },
  });
  assert.equal(quotaMetric(replies, "tokens", now, zh).detail, "9 次回复");
  assert.equal(quotaMetric(replies, "tokens", now, en).value, "42/s");
  assert.match(quotaMetric(replies, "tokens", now, en).hint, /own call/);
  // Replies timed only by the gaps between calls give a floor.
  const gaps = row({
    metrics: {
      replyRate: {
        tokensPerSecond: 8.25,
        calls: 4,
        tokensOut: 330,
        lowerBound: true,
      },
    },
  });
  assert.equal(quotaMetric(gaps, "tokens", now, en).value, "≥8.3/s");
  assert.match(quotaMetric(gaps, "tokens", now, en).hint, /at least this/);
});

test("a forecast from the whole window says so, and the budget reads in points", () => {
  const early = row({
    metrics: {
      burnRatePctPerHour: null,
      sampling: { elapsed: 120, required: 900, afterReset: true },
      outlook: {
        kind: "exhausts",
        basis: "window",
        ratePctPerHour: 25,
        beforeReset: true,
        exhaustsAt: "2026-10-21T14:24:00Z",
      },
      budget: { expectedUsedPercent: 28, paceDelta: 12.4, status: "ahead" },
    },
  });
  const burn = quotaMetric(early, "burn", now, en);
  assert.deepEqual(
    [burn.value, burn.detail, burn.available, burn.runsOut],
    ["~25.0%/h", "Wed 14:24", true, true],
  );
  assert.equal(burn.budgetPercent, 28);
  assert.match(burn.hint, /Estimated from the whole window/);
  assert.match(burn.hint, /12 pts ahead of budget/);
  const zhBurn = quotaMetric(early, "burn", now, zh);
  assert.match(zhBurn.hint, /按整个窗口估算/);
  assert.match(zhBurn.hint, /比预算超前 12 个点/);
  const under = row({
    metrics: {
      burnRatePctPerHour: 2,
      outlook: { kind: "exhausts", basis: "recent", beforeReset: false },
      budget: { expectedUsedPercent: 48, paceDelta: -8, status: "behind" },
    },
  });
  assert.match(quotaMetric(under, "burn", now, en).hint, /At the recent pace/);
  assert.match(quotaMetric(under, "quota", now, zh).hint, /比预算少用 8 个点/);
  assert.match(
    quotaMetric(
      row({
        metrics: {
          budget: { expectedUsedPercent: 41, paceDelta: -1, status: "onTrack" },
        },
      }),
      "quota",
      now,
      en,
    ).hint,
    /On budget/,
  );
});

test("remaining quota changes the figure without changing readings, risk or other measures", () => {
  const reading = row({
    usedPercent: 92,
    status: "critical",
    metrics: {
      burnRatePctPerHour: 12.5,
      outlook: {
        kind: "exhausts",
        beforeReset: true,
        exhaustsAt: "2026-10-21T12:40:00Z",
      },
      consumed: { used: 1200, capacity: 3000 },
    },
  });
  const before = JSON.stringify(reading);
  const remaining = { ...en, quotaDisplay: "remaining" as const };
  assert.equal(quotaMetric(reading, "quota", now, en).value, "92%");
  const displayed = quotaMetric(reading, "quota", now, remaining);
  assert.equal(displayed.value, "8%");
  assert.match(displayed.hint, /Quota remaining/);
  assert.deepEqual(
    quotaMetric(reading, "burn", now, remaining),
    quotaMetric(reading, "burn", now, en),
  );
  assert.deepEqual(
    quotaMetric(reading, "consumed", now, remaining),
    quotaMetric(reading, "consumed", now, en),
  );
  assert.equal(JSON.stringify(reading), before);
  assert.equal(
    quotaMetric(row({ usedPercent: null }), "quota", now, remaining).value,
    "--",
  );
  assert.equal(
    quotaMetric(
      row({ usedPercent: null, observedAt: "2026-10-21T11:00:00Z" }),
      "quota",
      now,
      remaining,
    ).value,
    "--",
  );
  const stale = quotaMetric(row({ status: "stale" }), "quota", now, remaining);
  assert.equal(stale.value, "60%");
  assert.equal(stale.available, true);
  assert.match(stale.hint, /stale/);
});

test("burn bars use liveWindow even without a rate, while quota bars keep stale and hide passed resets", () => {
  const liveNoRate = row({
    usedPercent: 40,
    metrics: {
      burnRatePctPerHour: null,
      outlook: { kind: "insufficient-data" },
    },
  });
  assert.equal(quotaMetric(liveNoRate, "burn", now, en).available, false);
  assert.equal(quotaBarPercent(liveNoRate, "burn", now, "consumed"), 40);
  assert.equal(quotaBarPercent(liveNoRate, "burn", now, "remaining"), 60);

  const staleBeforeReset = row({ usedPercent: 40, status: "stale" });
  assert.equal(quotaBarPercent(staleBeforeReset, "quota", now, "consumed"), 40);
  assert.equal(
    quotaBarPercent(staleBeforeReset, "quota", now, "remaining"),
    60,
  );
  assert.equal(
    quotaBarPercent(staleBeforeReset, "burn", now, "consumed"),
    null,
  );

  const resetExpired = row({
    usedPercent: 100,
    status: "critical",
    resetAt: "2026-10-21T11:00:00Z",
  });
  assert.equal(quotaBarPercent(resetExpired, "quota", now, "consumed"), null);
  assert.equal(quotaBarPercent(resetExpired, "burn", now, "consumed"), null);

  const missingPercent = row({ usedPercent: null });
  assert.equal(quotaBarPercent(missingPercent, "quota", now, "consumed"), null);
  assert.equal(quotaBarPercent(missingPercent, "burn", now, "consumed"), null);
});

test("capacity estimates extend consumed and cost hints without changing output speed", () => {
  const metrics = {
    consumed: { used: 150, capacity: null, unit: "tokens" },
    observedFrom: "2026-10-21T08:00:00Z",
    cost: { amounts: { USD: 3, CNY: 10 }, hours: 4 },
    replyRate: { tokensPerSecond: 42.7, calls: 9, tokensOut: 1200 },
  };
  const capacityEstimate = {
    tokens: 500,
    amounts: { USD: 15, CNY: 50 },
    from: "2026-10-21T08:00:00Z",
    to: "2026-10-21T12:00:00Z",
    usedPercent: 20,
  };
  const baseline = row({ metrics });
  const projected = row({ metrics: { ...metrics, capacityEstimate } });

  assert.deepEqual(
    quotaMetric(projected, "tokens", now, en),
    quotaMetric(baseline, "tokens", now, en),
  );
  const consumption = quotaMetric(projected, "consumed", now, en);
  const [consumedHint, tokensLine] = consumption.hint.split("\n");
  assert.equal(consumedHint, quotaMetric(baseline, "consumed", now, en).hint);
  assert.match(
    tokensLine,
    /full quota is about 500.*08:00.*12:00.*account used 20%.*this computer only.*other devices also counts/,
  );
  const [costHint, costLine] = quotaMetric(
    projected,
    "cost",
    now,
    en,
  ).hint.split("\n");
  assert.equal(costHint, quotaMetric(baseline, "cost", now, en).hint);
  assert.match(costLine, /50.*15.*account used 20%.*this computer only/);
  assert.match(
    quotaMetric(projected, "consumed", now, zh).hint,
    /整周期额度.*账号消耗.*本机数据/,
  );

  for (const measure of ["consumed", "cost"] as const) {
    assert.deepEqual(
      quotaMetricAvailability([projected], measure, now, en),
      quotaMetricAvailability([baseline], measure, now, en),
    );
  }

  const missingPrices = row({
    metrics: {
      ...metrics,
      capacityEstimate: { ...capacityEstimate, amounts: null },
    },
  });
  assert.equal(
    quotaMetric(missingPrices, "cost", now, en).hint,
    quotaMetric(baseline, "cost", now, en).hint,
  );
  const credits = row({
    metrics: {
      ...metrics,
      consumed: { used: 10, capacity: 50, unit: "credits" },
      capacityEstimate,
    },
  });
  assert.doesNotMatch(
    quotaMetric(credits, "consumed", now, en).hint,
    /full quota/,
  );
});
