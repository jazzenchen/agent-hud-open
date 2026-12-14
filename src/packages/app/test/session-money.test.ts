import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { addCatalog } from "@agent-hud/ui/format";
import {
  isPartial,
  moneyHelp,
  sessionMoney,
  unpricedHelp,
} from "../src/lib/sessions.ts";

addCatalog(
  "zh-Hans",
  JSON.parse(
    readFileSync(
      join(import.meta.dirname, "../../protocol/locales/zh-Hans.json"),
      "utf8",
    ),
  ),
);

test("a whole cost is the session's money, with nothing left out", () => {
  assert.deepEqual(
    sessionMoney({ cost: 1.5, pricedCost: 1.5, unpricedTokens: 0 }),
    { value: 1.5, unpriced: 0, currency: "USD" },
  );
});

test("a partly priced session keeps its priced calls' cost and counts the rest", () => {
  assert.deepEqual(
    sessionMoney({ cost: null, pricedCost: 0.4, unpricedTokens: 12_000 }),
    { value: 0.4, unpriced: 12_000, currency: "USD", other: undefined },
  );
  assert.deepEqual(
    sessionMoney({ cost: null, pricedCost: null, unpricedTokens: 900 }),
    { value: null, unpriced: 900, currency: "USD", other: undefined },
    "only unpriced calls leave no amount",
  );
  assert.deepEqual(
    sessionMoney({ cost: null }),
    { value: null, unpriced: 0, currency: "USD", other: undefined },
    "a row from before the fields existed",
  );
});

test("the tooltip names what a cost leaves out", () => {
  assert.equal(unpricedHelp(0), undefined);
  assert.equal(
    unpricedHelp(12_000, "en", ["Claude Code · qwen3-coder:30b"]),
    "12,000 more tokens came from models with no API list price and are not included: Claude Code · qwen3-coder:30b",
  );
  assert.equal(
    unpricedHelp(12_000, "zh-Hans"),
    "另有 12,000 个 Token 来自没有 API 价格的模型，未计入",
  );
});

test("a session is in the currency its API is priced in, and another's money is told apart", () => {
  const yuan = sessionMoney({ cost: 3.4, pricedCost: 3.4, currency: "CNY" });
  assert.deepEqual(yuan, { value: 3.4, unpriced: 0, currency: "CNY" });
  assert.equal(isPartial(yuan), false);
  assert.equal(moneyHelp(yuan), undefined);

  const mixed = sessionMoney({
    cost: null,
    pricedCost: 3.4,
    unpricedTokens: 0,
    currency: "CNY",
    otherCost: { amount: 0.64, currency: "USD" },
  });
  assert.equal(mixed.value, 3.4);
  assert.equal(isPartial(mixed), true);
  assert.equal(
    moneyHelp(mixed),
    "≈$0.64 more came from an API priced in another currency and is not included",
  );
  assert.equal(
    moneyHelp(mixed, "zh-Hans"),
    "另有 ≈$0.64 来自以其他货币计价的 API，未计入",
  );
});
