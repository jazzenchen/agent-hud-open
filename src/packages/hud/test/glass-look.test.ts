import { test } from "node:test";
import assert from "node:assert/strict";
import {
  glassLook,
  glassTransparency,
  glassTransparencyFromTint,
  readsLight,
} from "../src/scene/hud-ground.ts";

const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-9);
const look = {
  clearGlass: true,
  glassStyle: "clear" as const,
  solidTransparency: 1,
  dockTransparency: 0,
};

test("over Liquid Glass the slider runs from 0.3, fully tinted, to 0.6, clearest", () => {
  near(glassTransparency(0), 0.3);
  near(glassTransparency(0.5), 0.45);
  near(glassTransparency(1), 0.6);
  near(glassTransparency(2), 0.6);
  const drawn = glassLook(look, false);
  near(drawn.solidTransparency, 0.6);
  near(drawn.dockTransparency, 0.3);
});

test("under Reduce Transparency the HUD with Liquid Glass draws solid", () => {
  const drawn = glassLook(look, true);
  assert.equal(drawn.solidTransparency, 0);
  assert.equal(drawn.dockTransparency, 0);
});

test("without Liquid Glass the transparency chosen is drawn as it is", () => {
  const solid = { ...look, clearGlass: false };
  assert.deepEqual(glassLook(solid, false), solid);
});

test("over Liquid Glass a light look never turns to the dark look's ink", () => {
  assert.equal(readsLight(true, glassLook(look, false)), true);
});

test("the slider starts where the system's Liquid Glass slider is", () => {
  assert.equal(glassTransparencyFromTint(0), 1);
  assert.equal(glassTransparencyFromTint(1), 0);
  assert.equal(glassTransparencyFromTint(0.25), 0.75);
  assert.equal(glassTransparencyFromTint(-1), 1);
});
