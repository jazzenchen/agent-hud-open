import { test } from "node:test";
import assert from "node:assert/strict";
import "./catalogs.ts";
import {
  balanceColumns,
  hasBalanceMetrics,
  knowsDayCost,
  visibleBalances,
} from "../src/balance-rows.ts";
import { meterLabel, vendorsFromSnapshot } from "../src/model.ts";
import type { Snapshot } from "@agent-hud/protocol";

const rows = [
  {
    id: "deepseek:1:USD",
    accountId: "deepseek:1",
    vendor: "deepseek",
    label: "API balance",
    currency: "USD",
    amount: 0,
    notice: null,
  },
  {
    id: "deepseek:1:CNY",
    accountId: "deepseek:1",
    vendor: "deepseek",
    label: "API balance",
    currency: "CNY",
    amount: 9.92,
    notice: null,
  },
];

test("a pinned standalone API shows on the HUD even without its CLI detected", () => {
  const snapshot = {
    language: "zh-Hans",
    settings: {},
    quotas: [],
    providers: [{ id: "qwen", enabled: true, detected: false }],
    sessions: [],
    approvals: [],
    billing: [
      { ...rows[1], amount: 28.03 },
      {
        ...rows[1],
        id: "relay:local",
        vendor: "qwen",
        amount: 14.44,
        standalone: true,
      },
    ],
  } as unknown as Snapshot;
  const marks = vendorsFromSnapshot(snapshot, "simple");
  assert.deepEqual(
    marks.map((m) => m.key),
    ["deepseek", "qwen"],
  );
  assert.equal(meterLabel(marks[0]), "¥28");
  assert.equal(meterLabel(marks[1]), "¥14");
});

test("balance row settings hide and order currencies independently within an account", () => {
  assert.deepEqual(
    visibleBalances(rows).map((r) => r.currency),
    ["USD", "CNY"],
  );
  assert.deepEqual(
    visibleBalances(rows, { rows: [rows[1].id, rows[0].id] }).map(
      (r) => r.currency,
    ),
    ["CNY", "USD"],
  );
  assert.deepEqual(
    visibleBalances(rows, { hiddenRows: [rows[0].id] }).map((r) => r.currency),
    ["CNY"],
  );
  assert.deepEqual(
    visibleBalances(rows, { hiddenRows: rows.map((r) => r.id) }),
    [],
  );
  assert.deepEqual(
    visibleBalances(rows, { hiddenAccounts: ["deepseek:1"] }),
    [],
  );
  assert.deepEqual(
    visibleBalances(rows, {
      rows: ["temporarily-missing"],
      hiddenRows: ["temporarily-missing"],
    }).map((r) => r.currency),
    ["USD", "CNY"],
  );
});

test("workbuddy credit balances show total, plan and reward credits as numbers", () => {
  const wb = {
    id: "workbuddy:1:credits",
    accountId: "workbuddy:1",
    vendor: "workbuddy",
    label: "可用积分",
    currency: "credits",
    amount: 2099.53,
    planCredits: 499.53,
    rewardCredits: 1600,
    notice: null,
  };
  assert.deepEqual(balanceColumns(wb, "day", "quota", "zh-Hans"), [
    { name: "可用积分", value: "2,099.53" },
    { name: "套餐积分", value: "499.53" },
    { name: "奖励积分", value: "1,600" },
  ]);
});

test("workbuddy international credits show total, plan and reward credits", () => {
  const intl = {
    vendor: "workbuddy-intl",
    label: "可用积分",
    currency: "credits",
    amount: 450.37,
    planCredits: 250.37,
    rewardCredits: 200,
    notice: null,
  } as unknown as Parameters<typeof balanceColumns>[0];
  assert.deepEqual(balanceColumns(intl, "day", "quota", "zh-Hans"), [
    { name: "可用积分", value: "450.37" },
    { name: "套餐积分", value: "250.37" },
    { name: "奖励积分", value: "200" },
  ]);
});

test("a balance without readings stays visible when another account changes the metric", () => {
  const standalone = { ...rows[1], standalone: true, label: "My relay" };
  assert.equal(hasBalanceMetrics(standalone), false);
  for (const measure of ["quota", "cost", "burn"] as const) {
    assert.deepEqual(balanceColumns(standalone, "day", measure, "en"), [
      { name: "My relay", value: "¥9.92" },
    ]);
  }
});

test("a balance that knows no cost for the last 24 hours leaves the card to the agent's own usage", () => {
  // A custom API in DeepSeek Harness: the DeepSeek balance reads 0 and has
  // no cost for the day, though the agent made calls (#295).
  assert.equal(knowsDayCost(rows), false);
  assert.equal(knowsDayCost([]), false);
  const spent = {
    ...rows[1],
    metrics: {
      periods: {
        day: {
          from: "2026-12-01T00:00:00Z",
          to: "2026-12-02T00:00:00Z",
          hours: 24,
          cost: { amount: 1.2, currency: "CNY" },
          burnRate: null,
          runsOutAt: null,
          replyRate: null,
          consumed: null,
          tokensPerHour: null,
          series: [],
          coverage: { complete: true, notice: null },
        },
      },
    },
  };
  assert.equal(knowsDayCost([rows[0], spent]), true);
  const empty = { ...spent.metrics.periods.day, cost: null };
  const relay = { ...rows[1], metrics: { periods: { day: empty } } };
  assert.equal(hasBalanceMetrics(relay), false);
  assert.deepEqual(balanceColumns(relay, "day", "burn", "en"), [
    { name: "API balance", value: "¥9.92" },
  ]);
  // A quiet day must not hide a longer period, even if the cost is zero.
  const week = { ...empty, cost: { amount: 0, currency: "CNY" } };
  const active = { ...relay, metrics: { periods: { day: empty, week } } };
  assert.equal(hasBalanceMetrics(active), true);
  assert.equal(knowsDayCost([active]), false);
  assert.equal(balanceColumns(active, "week", "cost", "en")[0].value, "¥0.00");
});

test("WorkBuddy marks and detail rows use each site's latest balance", () => {
  const cn = "workbuddy";
  const intl = "workbuddy-intl";
  for (const [china, international] of [
    [450, null],
    [null, 620.37],
    [450, 620.37],
    [323, null],
    [null, 323],
  ] as const) {
    const billing = [
      [cn, china],
      [intl, international],
    ] as const;
    const snapshot = {
      language: "zh-Hans",
      settings: {},
      quotas: [],
      sessions: [],
      approvals: [],
      providers: [cn, intl].map((id) => ({
        id,
        enabled: true,
        detected: true,
      })),
      billing: billing.flatMap(([vendor, amount]) =>
        amount === null
          ? []
          : [
              {
                vendor,
                amount,
                currency: "credits",
                label: "可用积分",
                notice: null,
              },
            ],
      ),
    } as unknown as Snapshot;
    const marks = vendorsFromSnapshot(snapshot, "simple");
    for (const [vendor, amount] of billing) {
      const mark = marks.find((m) => m.key === vendor);
      const rows = visibleBalances(
        snapshot.billing.filter((b) => b.vendor === vendor),
      );
      if (amount === null) {
        assert.equal(rows.length, 0);
        assert.ok(!mark?.balance);
      } else {
        assert.ok(mark);
        assert.equal(rows.length, 1);
        const total = balanceColumns(rows[0], "day", "quota", "zh-Hans")[0]
          .value;
        assert.equal(total, String(amount));
        assert.equal(mark.balance, total);
        assert.equal(meterLabel(mark), String(Math.round(amount)));
      }
    }
  }
});
