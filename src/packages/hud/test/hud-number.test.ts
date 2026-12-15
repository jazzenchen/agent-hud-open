import { test } from "node:test";
import assert from "node:assert/strict";
import type { PanelLayout, Quota } from "@agent-hud/protocol";
import { windowReading } from "../src/held-reading.ts";
import { shownRows } from "../src/quota-rows.ts";

const now = Date.parse("2026-11-18T12:00:00Z");
const row = (window: string, usedPercent: number, status: string) =>
  ({
    id: `acct:${window}`,
    vendor: "antigravity",
    name: window,
    usedPercent,
    resetAt: "2026-11-18T17:00:00Z",
    status,
    account: "a@example.com",
    accountId: "acct",
  }) as Quota;
const quotas = [
  row("claude-5h", 100, "critical"),
  row("gemini-5h", 20, "normal"),
];
// What configuredVendors sets on a mark (model.ts `withShownWindows`).
const reading = (blocks: PanelLayout["blocks"]) => {
  const { used, heldUsed, level } = windowReading(
    shownRows(quotas, { blocks } as PanelLayout),
    now,
  );
  return [used, heldUsed, level];
};

test("the HUD number leaves out the windows the panel hides (Open #91)", () => {
  assert.deepEqual(reading({}), [100, null, "critical"]);
  assert.deepEqual(
    reading({ antigravity: { hiddenRows: ["acct:claude-5h"] } }),
    [20, null, "normal"],
  );
  assert.deepEqual(reading({ antigravity: { hiddenAccounts: ["acct"] } }), [
    null,
    null,
    "stale",
  ]);
});

test("the HUD number skips a spent pool for one the agent can still spend", () => {
  const window = (
    account: string,
    name: string,
    pool: string | null,
    allModels: boolean,
    usedPercent: number,
  ) => ({
    id: `${account}:${name}`,
    accountId: account,
    pool,
    allModels,
    usedPercent,
    status: usedPercent >= 100 ? "critical" : "normal",
    resetAt: "2026-11-18T17:00:00Z",
    windowDurationSeconds: name.endsWith("5h") ? 18_000 : 604_800,
  });
  const read = (rows: ReturnType<typeof window>[], shortestFirst = false) => {
    const { used, level } = windowReading(rows, now, shortestFirst);
    return [used, level];
  };
  const third = (weekly: number, fiveHours: number) => [
    window("a", "3p-weekly", "3rd-party", false, weekly),
    window("a", "3p-5h", "3rd-party", false, fiveHours),
  ];
  const gemini = (fiveHours: number, weekly: number) => [
    window("a", "gemini-5h", "Gemini", false, fiveHours),
    window("a", "gemini-weekly", "Gemini", false, weekly),
  ];
  // Both pools open: the most used window, as before.
  assert.deepEqual(read([...third(90, 60), ...gemini(25, 20)]), [90, "normal"]);
  // The third-party weekly window is spent: its 5-hour window goes with it,
  // and Gemini's tightest window reads, both with and without the switch.
  const spent = [...third(100, 60), ...gemini(25, 20)];
  assert.deepEqual(read(spent), [25, "critical"]);
  assert.deepEqual(read(spent, true), [25, "critical"]);
  // Every pool spent: the agent has nothing left.
  assert.deepEqual(read([...third(100, 60), ...gemini(100, 20)]), [
    100,
    "critical",
  ]);
  // A spent window over every model stops the agent, whatever pools remain.
  assert.deepEqual(
    read([
      window("a", "claude-5h", null, true, 100),
      window("a", "sonnet-weekly", null, false, 30),
    ]),
    [100, "critical"],
  );
  // A window no pool is named for stops alone.
  assert.deepEqual(
    read([
      window("a", "opus-weekly", null, false, 100),
      window("a", "sonnet-weekly", null, false, 70),
      window("a", "claude-5h", null, true, 40),
    ]),
    [70, "critical"],
  );
  // Another account's pool of the same name is its own.
  assert.deepEqual(
    read([
      window("a", "3p-weekly", "3rd-party", false, 100),
      window("b", "3p-weekly", "3rd-party", false, 30),
      window("a", "gemini-5h", "Gemini", false, 10),
    ]),
    [30, "critical"],
  );
});
