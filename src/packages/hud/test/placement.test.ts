import assert from "node:assert/strict";
import { test } from "node:test";
import { defaultHUDConfig } from "../src/model.ts";
import { parkedRect } from "../src/placement.ts";

const screen = { width: 1000, height: 800 };
const strip = { width: 200, height: 40 };

test("floating placement uses both axes independent of the dock edge", () => {
  assert.deepEqual(
    parkedRect(screen, strip, {
      ...defaultHUDConfig,
      edge: "bottom",
      floatingPosition: { x: 0.25, y: 0.5 },
    }),
    { x: 200, y: 380, ...strip },
  );
});

test("floating placement keeps the entire strip in the work area", () => {
  assert.deepEqual(
    parkedRect(screen, strip, {
      ...defaultHUDConfig,
      floatingPosition: { x: -0.25, y: 1.25 },
    }),
    { x: 0, y: 760, ...strip },
  );
});

test("a saved edge preference still applies before the first free drag", () => {
  assert.deepEqual(
    parkedRect(screen, strip, {
      ...defaultHUDConfig,
      mode: "simple",
      edge: "bottom",
    }),
    { x: 400, y: 760, ...strip },
  );
});
