import { test } from "node:test";
import assert from "node:assert/strict";
import {
  layoutMarks,
  pickedAgents,
  restingAgents,
} from "../src/resting-agents.ts";
import {
  provider,
  quota,
  snapshotWith,
} from "@agent-hud/protocol/test-fixtures";

const snapshot = snapshotWith({
  quotas: [
    quota({ id: "claude:w", vendor: "claude" }),
    quota({ id: "codex:w", usedPercent: null, status: "stale" }),
  ],
  billing: [
    {
      id: "d",
      vendor: "deepseek",
      label: "API balance",
      amount: 8.85,
      currency: "CNY",
      notice: null,
    },
  ],
  providers: [
    provider("kimi", { name: "Kimi" }),
    provider("cursor", { name: "Cursor" }),
  ],
});

test("a Simple panel shows windows' agents, then the agents billed by balance alone", () => {
  assert.deepEqual(restingAgents(snapshot, "simple"), [
    "claude",
    "codex",
    "deepseek",
    "kimi",
    "cursor",
  ]);
});

test("the notch glow shows windows with a level, then balances", () => {
  assert.deepEqual(restingAgents(snapshot, "notch"), [
    "claude",
    "deepseek",
    "kimi",
    "cursor",
  ]);
});

for (const mode of ["notch", "simple"] as const) {
  test(`${mode} shows standalone plans only through their readings`, () => {
    const plans = snapshotWith({
      providers: ["glm", "minimax"].map((id) =>
        provider(id, { quotaOnly: true }),
      ),
    });
    assert.deepEqual(restingAgents(plans, mode), []);
    plans.quotas = [quota({ vendor: "glm", usedPercent: 0, status: "normal" })];
    plans.billing = [{ ...snapshot.billing[0], vendor: "minimax", amount: 0 }];
    assert.deepEqual(restingAgents(plans, mode), ["glm", "minimax"]);
  });

  test(`${mode} keeps detected clients without quotas or sessions, but not disabled or absent clients`, () => {
    const onlyInstalled = snapshotWith({
      providers: [
        provider("codex", { name: "Codex" }),
        provider("chatgpt", { name: "ChatGPT" }),
        provider("claude", { name: "Claude", enabled: false }),
        provider("cursor", { name: "Cursor", detected: false }),
      ],
    });
    assert.deepEqual(restingAgents(onlyInstalled, mode), ["codex"]);
  });
}

test("marks follow the agent order set in Settings, also when the HUD has a list of its own", () => {
  // Open #31: Settings' agent order is the panel's block order; a balance block stands for its agent.
  const marks = ["claude", "openai", "deepseek", "cursor"].map((key) => ({
    key,
  }));
  const keys = (layout: Parameters<typeof layoutMarks>[1]) =>
    layoutMarks(marks, layout).map((mark) => mark.key);
  assert.deepEqual(keys({}), ["claude", "openai", "deepseek", "cursor"]);
  assert.deepEqual(keys({ order: ["api:deepseek", "codex", "claude"] }), [
    "deepseek",
    "openai",
    "claude",
    "cursor",
  ]);
  // A list of the HUD's own picks the marks; Settings' order still sorts them.
  assert.deepEqual(
    keys({
      order: ["api:deepseek", "cursor", "codex"],
      hud: { agents: ["Claude Code", "Cursor"] },
    }),
    ["cursor", "claude"],
  );
  assert.deepEqual(keys({ hud: { agents: ["Cursor", "Claude Code"] } }), [
    "claude",
    "cursor",
  ]);
  // One that names no mark here leaves Settings' order in charge.
  assert.deepEqual(keys({ order: ["cursor"], hud: { agents: ["kimi"] } }), [
    "cursor",
    "claude",
    "openai",
    "deepseek",
  ]);
});

test("a screen's agent list picks the panel's agents too, and one naming none of them picks all (Open #85)", () => {
  const keys = ["claude", "openai", "copilot", "workbuddy"];
  assert.deepEqual(
    [...pickedAgents(keys, { hud: { agents: ["claude", "codex"] } })],
    ["claude", "openai"],
  );
  assert.deepEqual([...pickedAgents(keys, { hud: { agents: ["pi"] } })], keys);
  assert.deepEqual([...pickedAgents(keys, {})], keys);
});
