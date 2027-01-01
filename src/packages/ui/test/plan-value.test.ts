import { test } from "node:test";
import assert from "node:assert/strict";
import { listPrice } from "../src/format.ts";
import {
  planValueLabels,
  planValueRatio,
  planValueRevision,
} from "../src/lib/plan-value.ts";

test("a list price is written as pricing pages write it", () => {
  assert.equal(listPrice(20, "USD", "en"), "$20");
  assert.equal(listPrice(19.99, "USD", "en"), "$19.99");
  assert.equal(listPrice(200, "USD", "zh-Hans"), "$200");
});

test("plan value refreshes when an account or tier changes, even with no new usage", () => {
  const cli = {
    id: "local",
    provider: "antigravity",
    label: "Antigravity CLI",
    plan: null,
    stale: false,
    checkedAt: null,
  };
  const signedIn = { ...cli, id: "signed-in", plan: "Google AI Ultra 20x" };
  const initial = { statisticsRevision: 7, accounts: [cli] };
  const revision = planValueRevision(initial);
  assert.notEqual(revision, planValueRevision({ ...initial, accounts: [] }));
  assert.notEqual(
    revision,
    planValueRevision({ ...initial, accounts: [{ ...cli, id: signedIn.id }] }),
  );
  assert.notEqual(
    revision,
    planValueRevision({
      ...initial,
      accounts: [{ ...cli, plan: signedIn.plan }],
    }),
  );
  assert.notEqual(
    revision,
    planValueRevision({ ...initial, statisticsRevision: 8 }),
  );
  assert.equal(
    revision,
    planValueRevision({
      ...initial,
      accounts: [{ ...cli, checkedAt: "2026-12-28T10:00:00Z" }],
    }),
    "a quota refresh alone does not reprice the ledger",
  );
});

test("an anonymous CLI reading, an unpriced tier, a free tier and a priced plan have distinct labels", () => {
  const cli = { name: "Antigravity CLI", plan: null, planLabel: null };
  assert.deepEqual(planValueLabels(cli, "en"), {
    title: "Antigravity CLI",
    subtitle: null,
    price: "Plan not reported",
  });
  const account = { ...cli, name: "me@example.com", planLabel: "Ultra" };
  assert.equal(planValueLabels(account, "en").price, "No monthly list price");
  assert.equal(
    planValueLabels({ ...account, planLabel: "Free", free: true }, "en").price,
    "Free",
  );
  const plan = {
    id: "antigravity.ultra20x",
    name: "Google AI Ultra 20x",
    monthlyUSD: 199.99,
    multiple: 20,
  };
  assert.deepEqual(planValueLabels({ ...account, plan }, "en"), {
    title: plan.name,
    subtitle: account.name,
    price: "$199.99/mo",
  });
  const monthlyPrice = {
    origin: "custom",
    currency: "CNY",
    amount: 148,
  } as const;
  assert.equal(
    planValueLabels({ ...account, plan, monthlyPrice }, "en").price,
    `${listPrice(148, "CNY", "en")}/mo`,
  );
  assert.equal(
    planValueLabels(
      { ...cli, monthlyPrice: { ...monthlyPrice, amount: 0 } },
      "en",
    ).price,
    "Free",
  );
});

test("a plan is valued in its own currency, never across two", () => {
  const cny = { currency: "CNY", amount: 148, origin: "custom" } as const;
  const value = (amounts: Record<string, number>, unpricedTokens = 0) => ({
    from: "2026-12-01T00:00:00Z",
    tokens: 1_000_000,
    amounts,
    unpricedTokens,
    indexing: false,
  });
  // A yuan plan against yuan worth: the like-for-like multiple, not Core's
  // dollar ratio (9) that divides a dollar value by a yuan price.
  assert.deepEqual(
    planValueRatio({
      plan: null,
      monthlyPrice: cny,
      ratio: 9,
      partial: false,
      value: value({ CNY: 296 }),
    }),
    { ratio: 2, partial: false },
  );
  // Worth also recorded in dollars makes the yuan reading a lower bound.
  assert.deepEqual(
    planValueRatio({
      plan: null,
      monthlyPrice: cny,
      ratio: 9,
      partial: false,
      value: value({ CNY: 296, USD: 1.5 }),
    }),
    { ratio: 2, partial: true },
  );
  // Unpriced calls leave the multiple a floor rather than a figure.
  assert.deepEqual(
    planValueRatio({
      plan: null,
      monthlyPrice: cny,
      ratio: 9,
      partial: false,
      value: value({ CNY: 296 }, 250_000),
    }),
    { ratio: 2, partial: true },
  );
  // Nothing recorded in yuan: unknown ("—"), not the dollar ratio and not zero.
  assert.deepEqual(
    planValueRatio({
      plan: null,
      monthlyPrice: cny,
      ratio: 9,
      partial: false,
      value: value({ USD: 12 }),
    }),
    { ratio: null, partial: false },
  );
  assert.deepEqual(
    planValueRatio({
      plan: null,
      monthlyPrice: cny,
      ratio: 9,
      partial: true,
      value: null,
    }),
    { ratio: null, partial: true },
  );
  // A dollar plan keeps Core's dollar ratio, and a free plan has none.
  assert.deepEqual(
    planValueRatio({
      plan: null,
      ratio: 1.5,
      partial: false,
      value: value({ USD: 30 }),
    }),
    { ratio: 1.5, partial: false },
  );
  assert.equal(
    planValueRatio({
      plan: null,
      monthlyPrice: { ...cny, amount: 0 },
      ratio: null,
      partial: false,
      value: value({ CNY: 296 }),
    }).ratio,
    null,
  );
});
