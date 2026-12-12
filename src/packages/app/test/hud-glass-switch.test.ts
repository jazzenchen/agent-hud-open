import { test } from "node:test";
import assert from "node:assert/strict";
import {
  getScreenHUDConfig,
  parseHUDConfigStore,
  updateScreenHUDConfig,
} from "../src/lib/hud-config-store.ts";

const screen = { id: "main", monitorIndex: 0, hasNotch: false };
const second = { ...screen, id: "second", monitorIndex: 1 };
const saved = { version: 3 as const, global: {}, screens: {} };

test("the glass switch on trial is one for every screen", () => {
  assert.equal(getScreenHUDConfig(saved, screen).clearGlass, false);
  const on = updateScreenHUDConfig(saved, screen.id, { clearGlass: true });
  const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(on)))!;
  assert.equal(getScreenHUDConfig(restored, screen).clearGlass, true);
  assert.equal(getScreenHUDConfig(restored, second).clearGlass, true);
});

test("a screen's own earlier glass choice gives way to the one switch", () => {
  const earlier = {
    version: 3 as const,
    global: {},
    screens: { [screen.id]: { clearGlass: true } },
  };
  const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(earlier)))!;
  assert.equal(getScreenHUDConfig(restored, screen).clearGlass, false);
});

test("a Mac's glass style is the clear one until chosen, and one for every screen", () => {
  assert.equal(getScreenHUDConfig(saved, screen).glassStyle, "clear");
  const regular = updateScreenHUDConfig(saved, screen.id, {
    clearGlass: true,
    glassStyle: "regular",
  });
  const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(regular)))!;
  assert.equal(getScreenHUDConfig(restored, second).glassStyle, "regular");
});

test("Liquid Glass set to Match system draws the clear glass at the system's transparency", () => {
  const on = updateScreenHUDConfig(saved, screen.id, {
    clearGlass: true,
    glassFollowsSystem: true,
    glassStyle: "regular",
    solidTransparency: 0.4,
  });
  assert.equal(getScreenHUDConfig(on, screen).glassFollowsSystem, true);
  assert.equal(getScreenHUDConfig(on, screen, 0).glassStyle, "clear");
  assert.equal(getScreenHUDConfig(on, screen, 0).solidTransparency, 1);
  assert.equal(getScreenHUDConfig(on, screen, 0).dockTransparency, 1);
  assert.ok(
    Math.abs(getScreenHUDConfig(on, second, 1).solidTransparency - 0.3) < 1e-9,
  );
});

test("Match system is off until chosen, and the sliders' own transparency stays", () => {
  const on = updateScreenHUDConfig(saved, screen.id, {
    clearGlass: true,
    glassStyle: "regular",
    solidTransparency: 0.4,
  });
  const restored = parseHUDConfigStore(JSON.parse(JSON.stringify(on)))!;
  assert.equal(getScreenHUDConfig(restored, second).glassFollowsSystem, false);
  assert.equal(getScreenHUDConfig(restored, screen, 0).solidTransparency, 0.4);
  assert.equal(getScreenHUDConfig(restored, screen, 0).glassStyle, "regular");
});

test("without Liquid Glass, or without a system tint, the transparency chosen stays", () => {
  const chosen = updateScreenHUDConfig(saved, screen.id, {
    solidTransparency: 0.4,
    glassFollowsSystem: true,
  });
  assert.equal(getScreenHUDConfig(chosen, screen, 0).solidTransparency, 0.4);
  const on = updateScreenHUDConfig(chosen, screen.id, { clearGlass: true });
  assert.equal(getScreenHUDConfig(on, screen).solidTransparency, 0.4);
});
