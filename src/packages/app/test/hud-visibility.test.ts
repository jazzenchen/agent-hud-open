import { test } from "node:test";
import assert from "node:assert/strict";
import { effectiveHudVisible } from "../src/lib/hud-config-store.ts";

test("session visibility override takes precedence over the saved setting", () => {
  assert.equal(effectiveHudVisible(false, true), false);
  assert.equal(effectiveHudVisible(true, false), true);
  assert.equal(effectiveHudVisible(false, undefined), false);
  assert.equal(effectiveHudVisible(true, undefined), true);
});

test("missing or cleared session override falls back to the saved setting", () => {
  assert.equal(effectiveHudVisible(null, true), true);
  assert.equal(effectiveHudVisible(null, false), false);
  assert.equal(effectiveHudVisible(null, undefined), true);
  assert.equal(effectiveHudVisible(undefined, false), false);
  assert.equal(effectiveHudVisible(undefined, undefined), true);
});
