import { test } from "node:test";
import assert from "node:assert/strict";
import type { Snapshot } from "@agent-hud/protocol";
import { apiLines } from "../src/api-lines.ts";

// Claude Code spends DeepSeek's API with a key merged into the signed-in
// DeepSeek account.
const snapshot = {
  providers: [
    {
      id: "claude",
      thirdPartyApis: [
        {
          id: "api:deepseek",
          name: "DeepSeek",
          shownUnder: "deepseek",
          accountId: "account:login",
          profile: "DeepSeek Platform",
          merged: true,
          balance: { label: "Balance", amount: 102.27, currency: "CNY" },
        },
        { id: "relay:a.example", name: "Mine", shownUnder: null },
      ],
    },
  ],
  billing: [
    {
      id: "account:login:CNY",
      accountId: "account:login",
      vendor: "deepseek",
      amount: 102.27,
      currency: "CNY",
    },
  ],
} as unknown as Snapshot;

test("an API whose account is drawn in its own block is only named", () => {
  const lines = apiLines(
    snapshot,
    "claude",
    new Map([["deepseek", undefined]]),
  );
  assert.deepEqual(
    lines.map((line) => [line.name, line.see]),
    [["DeepSeek Platform", true]],
  );
});

test("with that block off, or the account hidden in it, the agent shows the balance", () => {
  for (const shown of [
    new Map(),
    new Map([["deepseek", { hiddenAccounts: ["account:login"] }]]),
  ]) {
    const [line] = apiLines(snapshot, "claude", shown);
    assert.equal(line.see, false);
    assert.equal(line.balance?.amount, 102.27);
  }
  assert.deepEqual(apiLines(snapshot, "codex", new Map()), []);
});
