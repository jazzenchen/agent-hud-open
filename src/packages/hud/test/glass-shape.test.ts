import { test } from "node:test";
import assert from "node:assert/strict";
import {
  collapsedGlassShape,
  flushGlassShape,
} from "../src/scene/glass-shape.ts";

const box = { left: 100, top: 0, width: 60, height: 24 };

test("a dock folded against the top has its glass reach past the top, by its corner", () => {
  assert.deepEqual(flushGlassShape(box, "top", 10), {
    x: 100,
    y: -10,
    width: 60,
    height: 34,
    radius: 10,
  });
});

test("against the other edges the glass reaches past that edge alone", () => {
  assert.deepEqual(flushGlassShape(box, "bottom", 10), {
    x: 100,
    y: 0,
    width: 60,
    height: 34,
    radius: 10,
  });
  assert.deepEqual(flushGlassShape(box, "left", 10), {
    x: 90,
    y: 0,
    width: 70,
    height: 24,
    radius: 10,
  });
  assert.deepEqual(flushGlassShape(box, "right", 10), {
    x: 100,
    y: 0,
    width: 70,
    height: 24,
    radius: 10,
  });
});

test("a folded dock with no size has no glass", () => {
  assert.equal(flushGlassShape({ ...box, width: 0 }, "top", 10), null);
});

const end = { x: 100, y: -40, width: 400, height: 340, radius: 26 };
const strip = { x: 220, y: 0, width: 160, height: 32 };
const origin = { left: 0, top: 0 };

test("a notch panel's glass goes back into the notch's row", () => {
  assert.deepEqual(
    collapsedGlassShape(end, {
      mode: "notch",
      detached: false,
      edge: "top",
      strip,
      origin,
    }),
    { x: 220, y: -40, width: 160, height: 72, radius: 26 },
  );
});

test("a Simple panel's glass goes back into the dock, along its outer side", () => {
  const at = (edge: "top" | "bottom" | "left" | "right") =>
    collapsedGlassShape(end, {
      mode: "simple",
      detached: false,
      edge,
      strip,
      origin,
    });
  assert.deepEqual(at("top"), {
    x: 220,
    y: 32,
    width: 160,
    height: 1,
    radius: 26,
  });
  assert.deepEqual(at("bottom"), {
    x: 220,
    y: -1,
    width: 160,
    height: 1,
    radius: 26,
  });
  assert.deepEqual(at("left"), {
    x: 380,
    y: 0,
    width: 1,
    height: 32,
    radius: 26,
  });
  assert.deepEqual(at("right"), {
    x: 219,
    y: 0,
    width: 1,
    height: 32,
    radius: 26,
  });
});

test("a card's glass shrinks by 0.86 about the edge it opens from", () => {
  const card = { x: 0, y: 0, width: 100, height: 200, radius: 22 };
  assert.deepEqual(
    collapsedGlassShape(card, {
      mode: "simple",
      detached: true,
      edge: "top",
      strip,
      origin,
    }),
    { x: 7, y: 0, width: 86, height: 172, radius: 22 },
  );
});
