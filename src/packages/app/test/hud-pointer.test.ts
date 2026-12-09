import { test } from "node:test";
import assert from "node:assert/strict";
import {
  regionRectForElement,
  sameNativePointer,
} from "../src/lib/use-hud-pointer.ts";

test("sameNativePointer identifies identical pointer snapshots without object identity", () => {
  const base = {
    inside: true,
    point: { x: 420.5, y: 18 },
    buttons: 0,
    altKey: false,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
  };
  assert.equal(
    sameNativePointer(base, { ...base, point: { ...base.point } }),
    true,
  );
  assert.equal(sameNativePointer(base, { ...base, inside: false }), false);
  assert.equal(
    sameNativePointer(base, { ...base, point: { x: 421, y: 18 } }),
    false,
  );
  assert.equal(sameNativePointer(base, { ...base, altKey: true }), false);
  assert.equal(sameNativePointer(undefined, base), false);
});

test("regionRectForElement prefers static target bounds and converts them with page zoom", () => {
  let rectReads = 0;
  const animated = {
    dataset: {
      targetX: "200",
      targetY: "10",
      targetWidth: "540",
      targetHeight: "320",
    },
    getBoundingClientRect() {
      rectReads += 1;
      return { x: 240, y: 10, width: 460, height: 280 };
    },
  };
  assert.deepEqual(regionRectForElement(animated, { left: 10, top: 5 }, 1), {
    x: 200,
    y: 10,
    width: 540,
    height: 320,
  });
  assert.equal(rectReads, 0);

  // Windows text scaling at 125% (agent-hud-open #189): CSS pixels -> host points.
  assert.deepEqual(regionRectForElement(animated, { left: 10, top: 5 }, 1.25), {
    x: 250,
    y: 12.5,
    width: 675,
    height: 400,
  });
  assert.equal(rectReads, 0);
});

test("regionRectForElement falls back to DOM bounding rect and scales with page zoom", () => {
  let rectReads = 0;
  const ordinary = {
    dataset: {},
    getBoundingClientRect() {
      rectReads += 1;
      return { x: 310, y: 15, width: 200, height: 36 };
    },
  };
  assert.deepEqual(regionRectForElement(ordinary, { left: 10, top: 5 }, 1.25), {
    x: 375,
    y: 12.5,
    width: 250,
    height: 45,
  });
  assert.equal(rectReads, 1);
});
