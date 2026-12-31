import { test } from "node:test";
import assert from "node:assert/strict";
import { markKeys } from "../src/scene/flight-marks.ts";

// A flight names its two ends by client (`flights.rs` writes `Party.client`).
// TRAE's sessions say `trae-cn` while a dock that knows the agent as TRAE
// draws the mark under `trae`, and both keys draw the same artwork: the plane
// must reach the mark rather than a bubble beside the dock.

test("a flight to TRAE CN finds the mark its artwork is drawn as", () => {
  const keys = markKeys("trae-cn");
  assert.equal(keys[0], "trae-cn");
  assert.ok(keys.includes("trae"));
});

test("the same mark named by its other spelling keeps both keys", () => {
  const keys = markKeys("TRAE CN");
  assert.equal(keys[0], "trae-cn");
  assert.deepEqual(keys, ["trae-cn", "trae"]);
});

test("an agent with one client keeps its own key only", () => {
  assert.deepEqual(markKeys("claude"), ["claude"]);
  // Aliases resolve to the artwork's key, never to a second mark.
  assert.deepEqual(markKeys("codex"), ["openai"]);
  // Qoder's family draws one picture under three keys, its own first.
  assert.deepEqual(markKeys("Qoder"), ["qoder", "qoder-cn", "qoder-work"]);
  assert.deepEqual(markKeys("QoderWork")[0], "qoder-work");
});

test("a client with no artwork of its own is still named as itself", () => {
  assert.deepEqual(markKeys("someone-new"), ["someone-new"]);
});
