// What TRAE CN's own meter says, and what a reference price makes of it.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  CREDIT_RETAIL_CNY,
  DEEPSEEK_FLASH_CNY,
  DEEPSEEK_FLASH_USD,
  TRAE_CN_PLANS,
  creditsRetailCNY,
  defaultReference,
  editReference,
  estimatedApiValue,
  isTurnAggregate,
  modelDisclosure,
  paybackMultiple,
  planIdFromLabel,
  planMonthlyCNY,
  referenceCost,
  sumTurnCredits,
  traePlanById,
  turnIsAggregate,
} from "../src/lib/measured-usage.ts";

test("Auto is an undisclosed route, never a model name; an unnamed call is unknown", () => {
  assert.equal(modelDisclosure("Auto"), "auto");
  assert.equal(modelDisclosure(" auto "), "auto");
  assert.equal(modelDisclosure("Unknown"), "unknown");
  assert.equal(modelDisclosure("unknown"), "unknown");
  assert.equal(modelDisclosure(""), "unknown");
  assert.equal(modelDisclosure(null), "unknown");
  assert.equal(modelDisclosure("DeepSeek-V4.1-Flash"), "named");
  // A name that merely contains "auto" is a named model.
  assert.equal(modelDisclosure("auto-gpt"), "named");
});

test("a reference estimate is the same currency as its price, and reasoning is billed as output", () => {
  const cny = defaultReference("CNY");
  assert.equal(cny.currency, "CNY");
  assert.equal(referenceCost({ input: 1_000_000 }, cny), cny.input);
  assert.equal(
    referenceCost({ output: 1_000_000, reasoning: 1_000_000 }, cny),
    2 * cny.output,
  );
  assert.equal(referenceCost({ cacheRead: 1_000_000 }, cny), cny.cacheRead);
  assert.equal(referenceCost({ cacheWrite: 1_000_000 }, cny), cny.cacheWrite);
  assert.equal(referenceCost({}, cny), 0);
  // A dollar reference stays in dollars: the two are never summed.
  assert.equal(defaultReference("USD").currency, "USD");
});

test("the catalogue plans keep their published yuan, monthly and yearly apart", () => {
  assert.deepEqual(
    TRAE_CN_PLANS.map((plan) => plan.name),
    ["Lite", "Pro", "Pro+", "Ultra"],
  );
  assert.deepEqual(TRAE_CN_PLANS.map(planMonthlyCNY), [49, 99, 239, 699]);
  assert.deepEqual(
    TRAE_CN_PLANS.map((plan) => plan.recurringMonthlyCNY),
    [45, 89, 219, 629],
  );
  assert.deepEqual(
    TRAE_CN_PLANS.map((plan) => plan.yearlyCNY),
    [490, 990, 2390, 6990],
  );
  assert.equal(TRAE_CN_PLANS.length, 4);
});

test("payback is a like-for-like multiple inside one currency, unknown where a side is", () => {
  // 31 days of a 99-yuan plan costs its monthly price.
  assert.equal(paybackMultiple(99, 99), 1);
  assert.equal(paybackMultiple(198, 99), 2);
  // A stretch of half the cycle is compared against half the price.
  assert.equal(paybackMultiple(49.5, 99, { days: 15.5, cycleDays: 31 }), 1);
  assert.equal(paybackMultiple(null, 99), null);
  assert.equal(paybackMultiple(99, null), null);
  assert.equal(paybackMultiple(99, 0), null);
  assert.equal(paybackMultiple(0, 99), 0);
});

test("credits convert only at the add-on retail price, and unknown credits never become zero", () => {
  assert.equal(CREDIT_RETAIL_CNY, 0.05);
  assert.equal(creditsRetailCNY(15.1), 15.1 * 0.05);
  assert.equal(creditsRetailCNY(0), 0);
  assert.equal(creditsRetailCNY(null), null);
  assert.equal(creditsRetailCNY(undefined), null);
  assert.equal(creditsRetailCNY(Number.NaN), null);
});

test("TRAE's records are turns the service metered, not single model calls", () => {
  assert.equal(isTurnAggregate("trae-cn"), true);
  assert.equal(isTurnAggregate("trae"), false);
  assert.equal(isTurnAggregate("codex"), false);
  assert.equal(isTurnAggregate(null), false);
});

test("the reference is the catalogue's own deepseek-flash, yuan at home and dollars abroad", () => {
  // catalog.json: china 1,000,000 / 4,000,000 / 20,000 / 1,000,000 pico / token.
  assert.deepEqual(
    {
      name: DEEPSEEK_FLASH_CNY.name,
      currency: DEEPSEEK_FLASH_CNY.currency,
      input: DEEPSEEK_FLASH_CNY.input,
      output: DEEPSEEK_FLASH_CNY.output,
      cacheRead: DEEPSEEK_FLASH_CNY.cacheRead,
      cacheWrite: DEEPSEEK_FLASH_CNY.cacheWrite,
    },
    {
      name: "deepseek-flash",
      currency: "CNY",
      input: 1,
      output: 4,
      cacheRead: 0.02,
      cacheWrite: 1,
    },
  );
  // international 150,000 / 600,000 / 3,000 / 150,000: never summed into yuan.
  assert.deepEqual(
    [
      DEEPSEEK_FLASH_USD.currency,
      DEEPSEEK_FLASH_USD.input,
      DEEPSEEK_FLASH_USD.output,
      DEEPSEEK_FLASH_USD.cacheRead,
      DEEPSEEK_FLASH_USD.cacheWrite,
    ],
    ["USD", 0.15, 0.6, 0.003, 0.15],
  );
  assert.equal(defaultReference("CNY").id, DEEPSEEK_FLASH_CNY.id);
  assert.equal(defaultReference("USD").id, DEEPSEEK_FLASH_USD.id);
  // A million of each kind: yuan 1 + 4 + 0.02 + 1.
  assert.equal(
    referenceCost(
      { input: 1e6, output: 1e6, cacheRead: 1e6, cacheWrite: 1e6 },
      DEEPSEEK_FLASH_CNY,
    ),
    6.02,
  );
});

test("an estimate says when it is a floor, and is unknown rather than zero without any count", () => {
  assert.deepEqual(
    estimatedApiValue(
      { input: 2_000_000, output: 500_000, cacheRead: 0, cacheWrite: 0 },
      DEEPSEEK_FLASH_CNY,
    ),
    { amount: 4, currency: "CNY", partial: false },
  );
  // A kind the record did not report leaves a floor.
  assert.equal(
    estimatedApiValue({ input: 1e6 }, DEEPSEEK_FLASH_CNY)?.partial,
    true,
  );
  // Unpriced tokens on the record do too.
  assert.equal(
    estimatedApiValue(
      { input: 1e6, output: 0, cacheRead: 0, cacheWrite: 0 },
      DEEPSEEK_FLASH_CNY,
      { unpricedTokens: 10 },
    )?.partial,
    true,
  );
  // Nothing counted: unknown, never 0.
  assert.equal(estimatedApiValue(null, DEEPSEEK_FLASH_CNY), null);
  assert.equal(estimatedApiValue({}, DEEPSEEK_FLASH_CNY), null);
});

test("an edited reference keeps its currency and reads the owner's rates", () => {
  const edited = editReference(DEEPSEEK_FLASH_CNY, {
    name: "  my-reference  ",
    input: 2,
    output: 8,
    cacheRead: 0.04,
    cacheWrite: 2,
  });
  assert.equal(edited.currency, "CNY");
  assert.equal(edited.region, "china");
  assert.equal(edited.name, "my-reference");
  assert.equal(referenceCost({ input: 1e6, output: 1e6 }, edited), 10);
  // A blank name and a negative rate keep the catalogue's own.
  const kept = editReference(DEEPSEEK_FLASH_CNY, { name: "  ", input: -1 });
  assert.equal(kept.name, "deepseek-flash");
  assert.equal(kept.input, 1);
});

test("the plan opens on Pro+ and an unknown id falls back rather than pricing nothing", () => {
  assert.equal(traePlanById(undefined).id, "pro-plus");
  assert.equal(traePlanById("nope").id, "pro-plus");
  assert.equal(traePlanById("ultra").monthlyCNY, 699);
  assert.equal(traePlanById("pro-plus").monthlyCNY, 239);
  // 297 yuan of estimated value against Pro's 99 yuan month: three times over.
  assert.equal(paybackMultiple(297, traePlanById("pro").monthlyCNY), 3);
});

test("a plan the client reports by name opens the selector", () => {
  assert.equal(planIdFromLabel("Pro+"), "pro-plus");
  assert.equal(planIdFromLabel("pro plus"), "pro-plus");
  assert.equal(planIdFromLabel("PRO"), "pro");
  assert.equal(planIdFromLabel("Ultra"), "ultra");
  assert.equal(planIdFromLabel("Lite"), "lite");
  assert.equal(planIdFromLabel("Enterprisewide"), null);
  assert.equal(planIdFromLabel(null), null);
});

test("per-turn credits are summed only where the service reported them", () => {
  assert.equal(sumTurnCredits(null), null);
  assert.equal(sumTurnCredits([]), null);
  assert.equal(sumTurnCredits([{}, { credits: null }]), null);
  assert.equal(
    sumTurnCredits([
      { credits: { amount: 12.07 } },
      { credits: { amount: 3.03 } },
      { credits: {} },
    ]),
    15.1,
  );
  // Real zeroes stay zero.
  assert.equal(sumTurnCredits([{ credits: { amount: 0 } }]), 0);
});

test("a turn is an aggregate by Core's field, else by the client that metered it", () => {
  assert.equal(turnIsAggregate({ aggregate: true, source: "codex" }), true);
  assert.equal(turnIsAggregate({ aggregate: false, source: "trae-cn" }), false);
  assert.equal(turnIsAggregate({ source: "trae-cn" }), true);
  assert.equal(turnIsAggregate({ source: "codex" }), false);
});
