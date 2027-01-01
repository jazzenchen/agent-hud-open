import assert from "node:assert/strict";
import test from "node:test";
import { stripMetrics } from "../src/geometry.ts";
import { defaultHUDConfig, drawnConfig } from "../src/model.ts";

test("defaultHUDConfig without a physical notch draws as a hoverable Simple dock even with zero vendors", () => {
  const drawn = drawnConfig(defaultHUDConfig);
  assert.equal(drawn.hasNotch, false);
  assert.equal(drawn.mode, "simple");
  assert.equal(drawn.notchOut, false);
  assert.equal(drawn.notchDocked, undefined);

  const metrics = stripMetrics(drawn, []);
  assert.ok(
    metrics.width > 0 && metrics.height > 0,
    `expected non-zero resting strip bounds for empty-data default config, got ${metrics.width}x${metrics.height}`,
  );
});

test("drawnConfig preserves Notch mode and detached Notch tab when a physical notch exists", () => {
  const notched = {
    ...defaultHUDConfig,
    mode: "notch" as const,
    hasNotch: true,
    notchWidth: 185,
    notchHeight: 32,
  };
  assert.equal(drawnConfig(notched).mode, "notch");

  const detached = drawnConfig({ ...notched, notchOut: true, edge: "right" });
  assert.equal(detached.mode, "simple");
  assert.equal(detached.notchDocked, true);
});
