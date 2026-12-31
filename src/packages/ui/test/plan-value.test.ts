import { test } from "node:test";
import assert from "node:assert/strict";
import { listPrice } from "../src/format.ts";
import { planValueLabels, planValueRevision } from "../src/lib/plan-value.ts";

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
