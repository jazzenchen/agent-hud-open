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

test("glass that follows the system draws at the system's transparency, each surface its own", () => {
  const on = {
    ...updateScreenHUDConfig(saved, screen.id, {
      hudSurface: { glass: "system", transparency: 0.4 },
    }),
    panelSurfaces: {
      [screen.id]: { glass: "regular" as const, transparency: 0.4 },
    },
  };
  const drawn = getScreenHUDConfig(on, screen, 0);
  assert.equal(drawn.hudSurface.transparency, 1);
  assert.equal(drawn.dockTransparency, 1);
  // The panel's own glass does not follow the system.
  assert.equal(drawn.panelSurface.transparency, 0.4);
  assert.equal(drawn.solidTransparency, 0.4);
  const tinted = getScreenHUDConfig(on, screen, 1);
  assert.ok(Math.abs(tinted.dockTransparency - 0.3) < 1e-9);
  // Without a system tint the transparency chosen stays.
  assert.equal(getScreenHUDConfig(on, screen).dockTransparency, 0.4);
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
