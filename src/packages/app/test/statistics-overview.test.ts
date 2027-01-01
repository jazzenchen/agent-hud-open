import { test } from "node:test";
import assert from "node:assert/strict";
import type { PlanValueAccount, StatisticsResponse } from "@agent-hud/protocol";
import {
  DAY,
  addDays,
  cacheHit,
  dayKey,
  planPriceForDays,
  planPrices,
  planReturn,
  rangeSpan,
  startOfDay,
  weekStart,
} from "../src/statistics/dashboard/model.ts";
import {
  dayFacts,
  heatmapDays,
  quartileLevels,
  type Day,
} from "../src/statistics/dashboard/days.ts";

const tokens = (input: number, cacheRead = 0) => ({
  input,
  output: 0,
  reasoning: 0,
  cacheWrite: 0,
  cacheRead,
});

/** A response with one bucket a day from `from`, each day's tokens given. */
function response(
  from: number,
  values: number[],
  extra: Partial<StatisticsResponse> = {},
): StatisticsResponse {
  return {
    kind: "statistics",
    dataRevision: 1,
    generatedAt: new Date(from).toISOString(),
    query: {
      from: new Date(from).toISOString(),
      to: new Date(addDays(from, values.length)).toISOString(),
      bucketMinutes: 1440,
      tokenKinds: ["input"],
      timeZone: "UTC",
    },
    totals: { tokens: tokens(0), selectedTokens: 0, cost: null },
    buckets: values.map((value, index) => ({
      timestamp: new Date(addDays(from, index)).toISOString(),
      tokens: tokens(value),
      selectedTokens: value,
      models: (value ? { "claude-model:opus": value } : {}) as Record<
        string,
        number
      >,
      modelCostsUSD: (value
        ? { "claude-model:opus": value / 1000 }
        : {}) as Record<string, number>,
    })),
    providers: [],
    planUse: [],
    models: [],
    available: {
      providers: [{ id: "claude", name: "Claude Code" }],
      models: [{ id: "claude-model:opus", provider: "claude", name: "Opus" }],
    },
    coverage: {
      state: "complete",
      partial: false,
      observedFrom: null,
      observedTo: null,
      pendingSources: 0,
      unattributedEvents: 0,
      unavailableProviders: [],
      notice: null,
    },
    recent: [],
    heatmap: {
      from: "",
      to: "",
      tokens: [],
      intensity: [],
      models: [],
      coverage: {
        state: "complete",
        partial: false,
        observedFrom: null,
        observedTo: null,
        pendingSources: 0,
        unattributedEvents: 0,
        unavailableProviders: [],
        notice: null,
      },
    },
    ...extra,
  };
}

test("a range of days starts at a local midnight and counts today as its last day", () => {
  const now = new Date(2026, 10, 6, 14, 30).getTime();
  const week = rangeSpan({ id: "7d" }, now);
  assert.equal(week.from, new Date(2026, 9, 31).getTime());
  assert.equal(week.to, now);
  assert.equal(week.bucketMinutes, 1440);
  const today = rangeSpan({ id: "today" }, now);
  assert.equal(today.from, startOfDay(now));
  assert.equal(today.bucketMinutes, 60);
  const day = rangeSpan({ id: "day", day: "2026-11-03" }, now);
  assert.equal(day.from, new Date(2026, 10, 3).getTime());
  assert.equal(day.to, new Date(2026, 10, 4).getTime());
  assert.equal(rangeSpan({ id: "1y" }, now).weekly, true);
});

test("weeks start on Monday", () => {
  // 2026-11-06 is a Friday.
  assert.equal(
    dayKey(weekStart(new Date(2026, 10, 6, 9).getTime())),
    "2026-11-02",
  );
});

test("the cache hit rate is cache reads over all input, and none without input", () => {
  assert.equal(cacheHit(tokens(1, 3)), 0.75);
  assert.equal(cacheHit(tokens(0)), null);
  assert.equal(cacheHit(tokens(50, 0)), 0);
  assert.equal(cacheHit(tokens(0, 3)), 1);
  assert.equal(
    cacheHit({ ...tokens(120, 60), cacheWrite: 20, output: 900 }),
    0.3,
  );
  assert.equal(cacheHit({ input: 120, cacheRead: 60 }), null);
  assert.equal(cacheHit({ input: 120, cacheWrite: 0 }), null);
  assert.equal(cacheHit({ cacheRead: 60, cacheWrite: 0 }), null);
  for (const n of [-1, NaN, 1.5, Infinity, null]) {
    assert.equal(cacheHit(tokens(120, n as number)), null);
  }
});

const use = (provider: string, usd: number, partial = false) => ({
  provider,
  tokens: 1,
  usd,
  series: [],
  unpriced: false,
  partial,
});

test("a provider's combined usage needs all of its subscription prices", () => {
  const paid: PlanValueAccount = {
    id: "first",
    name: "First",
    provider: "codex",
    planLabel: null,
    plan: { id: "plus", name: "Plus", monthlyUSD: 20, multiple: 1 },
    value: null,
    ratio: null,
    partial: false,
    unavailable: null,
    advice: null,
  };
  const unknown = { ...paid, id: "second", plan: null, planLabel: "Custom" };
  const cny: PlanValueAccount = {
    ...paid,
    id: "second",
    monthlyPrice: { currency: "CNY", amount: 148, origin: "custom" },
  };
  const other = { ...paid, provider: "claude", id: "third" };
  const prices = (accounts: PlanValueAccount[]) =>
    planPrices({
      kind: "plan_value",
      generatedAt: "",
      checked: "",
      from: "",
      to: "",
      accounts,
    });
  const span = { from: 0, to: 30 * DAY };
  const data = response(0, [], {
    planUse: [use("codex", 60), use("claude", 40)],
  });
  for (const pair of [
    [paid, cny],
    [cny, paid],
    [paid, unknown],
    [unknown, paid],
  ]) {
    assert.equal(planReturn(data, prices(pair), span), null);
    assert.deepEqual(planReturn(data, prices([...pair, other]), span), {
      value: 40,
      price: 20,
      ratio: 2,
      partial: false,
    });
  }
  assert.equal(prices([paid, { ...paid, id: "second" }]).get("codex"), 40);
  assert.equal(prices([paid, { ...unknown, free: true }]).get("codex"), 20);
  assert.equal(
    prices([
      paid,
      { ...cny, monthlyPrice: { ...cny.monthlyPrice!, amount: 0 }, free: true },
    ]).get("codex"),
    20,
  );
});

test("a plan costs at least one day even early today", () => {
  assert.equal(planPriceForDays(200, 9 / 24), 200 / 30);
  assert.equal(planPriceForDays(200, 1.5), 10);
});

test("the plans' return prices the plans for as long as the range", () => {
  const data = response(0, [], { planUse: [use("claude", 300)] });
  const plan = planReturn(data, new Map([["claude", 200]]), {
    from: 0,
    to: 15 * DAY,
  });
  assert.deepEqual(plan, { value: 300, price: 100, ratio: 3, partial: false });
  assert.equal(planReturn(data, new Map(), { from: 0, to: 1 }), null);
});

test("the plans' return is a lower bound where one of its plans' worth is", () => {
  const prices = new Map([
    ["claude", 200],
    ["grok-bot", 30],
  ]);
  const span = { from: 0, to: 30 * DAY };
  const returned = (planUse: StatisticsResponse["planUse"]) =>
    planReturn(response(0, [], { planUse }), prices, span);
  // $415 + $45 on $200 + $30 of plans.
  assert.deepEqual(returned([use("claude", 415), use("grok-bot", 45, true)]), {
    value: 460,
    price: 230,
    ratio: 2,
    partial: true,
  });
  // An unpriced plan, or one with no calls in the range, changes nothing.
  assert.deepEqual(
    returned([
      use("claude", 400),
      use("cursor", 50, true),
      { ...use("grok-bot", 0, true), tokens: 0 },
    ]),
    { value: 400, price: 200, ratio: 2, partial: false },
  );
});

test("planPrices uses custom USD overrides and excludes CNY plans from USD totals", () => {
  const prices = planPrices({
    kind: "plan_value",
    generatedAt: "2026-12-26T00:00:00Z",
    checked: "2026-11-29",
    from: "2026-11-26T00:00:00Z",
    to: "2026-12-26T00:00:00Z",
    accounts: [
      {
        id: "claude:a",
        provider: "claude",
        name: "a",
        planLabel: "Ultra",
        plan: {
          id: "claude.max20x",
          name: "Ultra",
          monthlyUSD: 200,
          multiple: 10,
        },
        monthlyPrice: { currency: "USD", amount: 120, origin: "custom" },
        value: null,
        ratio: null,
        partial: false,
        unavailable: null,
        advice: null,
      },
      {
        id: "glm:a",
        provider: "glm",
        name: "g",
        planLabel: "Pro",
        plan: null,
        monthlyPrice: { currency: "CNY", amount: 49, origin: "custom" },
        value: null,
        ratio: null,
        partial: false,
        unavailable: null,
        advice: null,
      },
    ],
  });
  assert.equal(prices.get("claude"), 120);
  assert.equal(prices.has("glm"), false);
});

test("the heatmap shows the asked weeks and marks the days before the record", () => {
  const now = new Date(2026, 10, 6, 12).getTime();
  const first = new Date(2026, 10, 3).getTime();
  const data = response(first, [5, 0, 7, 1]);
  const { weeks } = heatmapDays(data, null, now, 4);
  assert.equal(weeks.length, 4);
  assert.equal(weeks[3][0].key, "2026-11-02");
  assert.equal(weeks[3][0].outside, true, "the day before the record");
  assert.equal(weeks[3][1].value, 5);
  assert.equal(weeks[3][5].outside, true, "tomorrow");
});

test("levels split the active days into quartiles, so one big day does not wash out the rest", () => {
  const level = quartileLevels([0, 1, 2, 3, 4, 1000]);
  assert.equal(level(0), 0);
  assert.equal(level(1), 1);
  assert.equal(level(3), 2);
  assert.equal(level(4), 3);
  assert.equal(level(1000), 4);
});

test("the day facts count active days, the busiest and the runs, today still open", () => {
  const day = (key: string, value: number, outside = false): Day => ({
    key,
    start: Date.parse(`${key}T00:00:00`),
    value,
    outside,
  });
  const facts = dayFacts([
    [
      day("2026-11-01", 0, true),
      day("2026-11-02", 3),
      day("2026-11-03", 9),
      day("2026-11-04", 0),
      day("2026-11-05", 2),
      day("2026-11-06", 4),
      day("2026-11-07", 0),
    ],
  ]);
  assert.equal(facts.activeDays, 4);
  assert.equal(facts.recordedDays, 6);
  assert.equal(facts.busiest?.key, "2026-11-03");
  assert.equal(facts.streak, 2);
  assert.equal(facts.longest, 2);
  assert.equal(facts.average, 4.5);
});
