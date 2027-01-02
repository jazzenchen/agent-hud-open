import { test } from "node:test";
import assert from "node:assert/strict";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import {
  getScreenHUDConfig,
  parseHUDConfigStore,
  updateScreenHUDConfig,
} from "../src/lib/hud-config-store.ts";

test("meter visibility and segment dots are independent, per-display and off by default", () => {
  const screen = { id: "main", monitorIndex: 0, notch: null };
  const second = { ...screen, id: "second", monitorIndex: 1 };
  const saved = { version: 3 as const, global: {}, screens: {} };
  for (const key of ["segmentDots", "hideExhaustedMeters"] as const) {
    assert.equal(getScreenHUDConfig(saved, screen)[key], false);
    const changed = updateScreenHUDConfig(saved, screen.id, { [key]: true });
    const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(changed)))!;
    assert.equal(getScreenHUDConfig(restored, screen)[key], true);
    assert.equal(getScreenHUDConfig(restored, second)[key], false);
    const reset = updateScreenHUDConfig(restored, screen.id, {
      [key]: defaultHUDConfig[key],
    });
    assert.equal(getScreenHUDConfig(reset, screen)[key], false);
    const malformed = parseHUDConfigStore({
      ...saved,
      screens: { main: { [key]: "true" } },
    })!;
    assert.equal(getScreenHUDConfig(malformed, screen)[key], false);
  }
});
