import { test } from "node:test";
import assert from "node:assert/strict";
import {
  GLASS_SWITCH,
  getScreenHUDConfig,
  parseHUDConfigStore,
  updateScreenHUDConfig,
} from "../src/lib/hud-config-store.ts";

const screen = { id: "main", monitorIndex: 0, hasNotch: false };
const saved = { version: 3 as const, global: {}, screens: {} };

test("a screen that chose glass keeps the choice, read as off while the switch is withheld", () => {
  const chosen = updateScreenHUDConfig(saved, screen.id, { clearGlass: true });
  const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(chosen)))!;
  assert.equal(restored.screens[screen.id]?.clearGlass, true);
  assert.equal(getScreenHUDConfig(restored, screen).clearGlass, GLASS_SWITCH);
});
