import { test } from "node:test";
import assert from "node:assert/strict";
import { devicePlace } from "../src/scene/flight-device.ts";

const bubble = { x: 130, y: 130, width: 40, height: 40 };
const frame = { width: 300, height: 300 };
test("outgoing devices are clockwise, incoming devices counterclockwise", () => {
  for (const [edge, x, y] of [
    ["top", 1, 0],
    ["right", 0, 1],
    ["bottom", -1, 0],
    ["left", 0, -1],
  ] as const) {
    for (const incoming of [true, false]) {
      const { center } = devicePlace(edge, incoming, bubble, bubble, [], frame);
      const step = (incoming ? -1 : 1) * 47;
      assert.deepEqual(center, { x: 150 + x * step, y: 150 + y * step });
    }
  }
});
test("a device clears occupied bubbles and moves inward at the corner", () => {
  const other = { ...bubble, x: 176 };
  assert.equal(
    devicePlace("top", false, bubble, bubble, [other], frame).center.x,
    243,
  );
  const corner = { ...bubble, x: 260, y: 0 };
  const { center } = devicePlace("top", false, corner, corner, [], frame);
  assert.ok(center.x + 20 <= frame.width && center.y - 20 > 40);
});
