import { test } from "node:test";
import assert from "node:assert/strict";
import {
  darkensWithSee,
  glassLook,
  glassTransparencyFromTint,
} from "../src/scene/hud-ground.ts";

const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-9);
const look = {
  mode: "simple" as const,
  solidTransparency: 1,
  dockTransparency: 0.25,
  panelSurface: { glass: "clear" as const, transparency: 1 },
  hudSurface: { glass: "clear" as const, transparency: 0.25 },
};

test("over Liquid Glass the slider's whole range is drawn as chosen", () => {
  assert.deepEqual(glassLook(look, false), look);
});

test("under Reduce Transparency the HUD with Liquid Glass draws solid", () => {
  const drawn = glassLook(look, true);
  assert.equal(drawn.solidTransparency, 0);
  assert.equal(drawn.dockTransparency, 0);
});

test("without Liquid Glass the transparency chosen is drawn as it is", () => {
  const solid = {
    ...look,
    panelSurface: { glass: "off" as const, transparency: 1 },
    hudSurface: { glass: "off" as const, transparency: 0.25 },
  };
  assert.deepEqual(glassLook(solid, true), solid);
});

test("under Reduce Transparency only the surface with glass draws solid", () => {
  const dockOnly = {
    ...look,
    panelSurface: { glass: "off" as const, transparency: 1 },
  };
  const drawn = glassLook(dockOnly, true);
  assert.equal(drawn.solidTransparency, 1);
  assert.equal(drawn.dockTransparency, 0);
});

test("a light ground keeps its own light over regular glass only", () => {
  assert.equal(darkensWithSee({ clearGlass: true, glassStyle: "clear" }), true);
  assert.equal(
    darkensWithSee({ clearGlass: true, glassStyle: "regular" }),
    false,
  );
  assert.equal(darkensWithSee({ clearGlass: true }), true);
});

test("Match system runs from bare glass, the system's clearest, to plainly tinted", () => {
  assert.equal(glassTransparencyFromTint(0), 1);
  near(glassTransparencyFromTint(1), 0.3);
  near(glassTransparencyFromTint(0.5), 0.65);
  assert.equal(glassTransparencyFromTint(-1), 1);
  near(glassTransparencyFromTint(2), 0.3);
});
