import { test } from "node:test";
import assert from "node:assert/strict";
import { drawnConfig } from "@agent-hud/hud/model";
import { modeStepText } from "../src/guide/copy.ts";
import {
  getScreenHUDConfig,
  hasHUDStyleOverrides,
  type HUDConfigStore,
} from "../src/lib/hud-config-store.ts";
import { modePatch } from "../src/lib/mode-patch.ts";

const plain = { id: "side", monitorIndex: 1, notch: null };

test("a free drop alone is not an override of the shared style", () => {
  const position = { floatingPosition: { x: 0.22, y: 0.83 } };
  const store: HUDConfigStore = {
    version: 3,
    global: {},
    screens: { side: position },
  };
  assert.deepEqual(
    getScreenHUDConfig(store, { ...plain, floatingDrag: true })
      .floatingPosition,
    position.floatingPosition,
  );
  assert.equal(getScreenHUDConfig(store, plain).floatingPosition, null);
  assert.deepEqual(store.screens.side, position);
  assert.equal(hasHUDStyleOverrides(position, false), false);
  assert.equal(
    hasHUDStyleOverrides({ ...position, autoHide: true }, false),
    false,
  );
  assert.equal(
    hasHUDStyleOverrides({ ...position, simpleSize: 32 }, false),
    true,
  );
  assert.equal(hasHUDStyleOverrides({ notchLogos: true }, false), false);
  assert.equal(hasHUDStyleOverrides({ notchLogos: true }, true), true);
});
const builtIn = {
  id: "main",
  monitorIndex: 0,
  notch: { x: 664, y: 0, width: 185, height: 32 },
};

test("an old Notch or detached tab on a plain screen becomes a floating dock in place", () => {
  const store: HUDConfigStore = {
    version: 3,
    global: {},
    screenDefaults: { mode: "notch" },
    screens: {},
  };
  assert.equal(getScreenHUDConfig(store, plain).mode, "simple");
  for (const notchOut of [false, true]) {
    store.screens.side = {
      mode: "notch",
      notchOut,
      notchLogos: false,
      edge: "right",
      offset: 0.37,
      simpleStyle: "bars",
    };
    const chosen = getScreenHUDConfig(store, plain);
    assert.equal(chosen.mode, "simple");
    assert.equal(chosen.notchOut, false);
    assert.equal(chosen.notchWidth, 0);
    assert.equal(chosen.notchHeight, 0);
    const dock = drawnConfig(chosen);
    assert.equal(dock.notchDocked, undefined);
    assert.equal(dock.edge, "right");
    assert.equal(dock.offset, 0.37);
    assert.equal(dock.simpleStyle, "bars");
    assert.equal(getScreenHUDConfig(store, builtIn).mode, "notch");
  }
});

test("the same top-centre drop rests in a notch only on the built-in notched screen", () => {
  const store: HUDConfigStore = { version: 3, global: {}, screens: {} };
  const floating = { mode: "simple", edge: "top", offset: 0.5 } as const;
  store.screens = { main: floating, side: floating };
  assert.equal(drawnConfig(getScreenHUDConfig(store, plain)).mode, "simple");
  const resting = getScreenHUDConfig(store, builtIn);
  assert.equal(resting.mode, "simple");
  assert.equal(resting.notchWidth, 185);
  assert.equal(resting.notchHeight, 32);
  assert.equal(drawnConfig(resting).mode, "notch");
  store.screens.main = { mode: "notch", notchOut: true, edge: "right" };
  const tab = getScreenHUDConfig(store, builtIn);
  assert.equal(drawnConfig(tab).notchDocked, true);
  assert.equal(
    drawnConfig({ ...tab, ...modePatch(tab, "notch") }).mode,
    "notch",
  );
});

test("the guide on a plain display teaches dragging without offering a mode", () => {
  const t = (key: string) => key;
  assert.equal(
    modeStepText(false, 2, t).body,
    "A small dock you can drag to any edge.",
  );
  assert.equal(modeStepText(true, 2, t).title, "Display mode");
});
