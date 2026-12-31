import { test } from "node:test";
import assert from "node:assert/strict";
import {
  agentChoices,
  agentKey,
  hasMeasured,
  localAgentChoices,
} from "../src/statistics/agent-choices.ts";

// The Usage page's agent strip ("All agents | Codex | DeepSeek") and the token
// section's filter both come from the ledger, which only knows agents it
// measured. A client that keeps no measured usage (TRAE CN and every hook-only
// agent) must still be selectable while its sessions are here — under its own
// name, without merging two agents into one, and without a fake zero.

test("two agents stay two: trae and trae-cn are not one", () => {
  assert.equal(agentKey("TRAE CN"), "trae cn");
  assert.notEqual(agentKey("trae"), agentKey("trae-cn"));
  const choices = agentChoices(
    [{ id: "trae", name: "TRAE" }],
    [{ id: "trae-cn", name: "TRAE CN" }],
  );
  assert.deepEqual(
    choices.map((choice) => choice.id),
    ["trae", "trae-cn"],
  );
});

test("a local agent the ledger never measured joins the strip", () => {
  const local = localAgentChoices(
    [{ source: "trae-cn" }, { source: "codex" }],
    [{ id: "trae-cn", name: "TRAE CN" }],
    ["codex"],
    (source) => source,
  );
  assert.deepEqual(local, [{ id: "trae-cn", name: "TRAE CN" }]);
});

test("the strip keeps the ledger's agents first and its spelling", () => {
  const strip = agentChoices(
    [
      { id: "codex", name: "Codex" },
      { id: "claude", name: "Claude" },
    ],
    [{ id: "trae-cn", name: "TRAE CN" }],
  );
  assert.deepEqual(
    strip.map((choice) => choice.name),
    ["Codex", "Claude", "TRAE CN"],
  );
});

test("a source without a provider row is named by its own source", () => {
  assert.deepEqual(
    localAgentChoices(
      [{ source: "mystery" }],
      [{ id: "trae-cn", name: "TRAE CN" }],
      [],
      (source) => `named:${source}`,
    ),
    [{ id: "mystery", name: "named:mystery" }],
  );
});

test("a candidate in available.providers is not a measurement", () => {
  // Core lists TRAE CN as available while the answer measured nothing of it.
  const available = [{ id: "codex" }, { id: "trae-cn" }];
  const rows = [{ id: "codex" }];
  assert.equal(
    hasMeasured(
      ["trae-cn"],
      rows.map((row) => row.id),
    ),
    false,
  );
  assert.equal(
    hasMeasured(
      ["codex"],
      rows.map((row) => row.id),
    ),
    true,
  );
  assert.ok(available.some((provider) => provider.id === "trae-cn"));
});

test("a selection of unmeasured agents has no figure, only an answer", () => {
  assert.equal(hasMeasured(null, ["codex"]), true);
  assert.equal(hasMeasured(["codex"], ["codex"]), true);
  assert.equal(hasMeasured(["codex", "trae-cn"], ["codex"]), true);
  // Only unmeasured: unknown, not zero, and never everyone's usage.
  assert.equal(hasMeasured(["trae-cn"], ["codex", "claude"]), false);
  assert.equal(hasMeasured([], ["codex"]), false);
});
