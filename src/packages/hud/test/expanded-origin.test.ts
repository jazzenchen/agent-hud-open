import { test } from "node:test";
import assert from "node:assert/strict";
import { expandedOrigin } from "../src/scene/expanded-origin.ts";

test("expandedOrigin anchors composited scale to the resting strip along each edge", () => {
  const strip = { x: 400, y: 0, width: 200, height: 32 };
  const centered = { x: 250, y: 0, width: 500, height: 300 };
  assert.equal(expandedOrigin("top", centered, strip), "50.0% 0%");

  const corner = { x: 0, y: 600, width: 500, height: 300 };
  const bottomLeft = { x: 20, y: 868, width: 160, height: 32 };
  assert.equal(expandedOrigin("bottom", corner, bottomLeft), "20.0% 100%");

  const leftFrame = { x: 0, y: 200, width: 420, height: 400 };
  const leftStrip = { x: 0, y: 260, width: 32, height: 80 };
  assert.equal(expandedOrigin("left", leftFrame, leftStrip), "0% 25.0%");

  const rightFrame = { x: 1020, y: 200, width: 420, height: 400 };
  const rightStrip = { x: 1408, y: 500, width: 32, height: 200 };
  assert.equal(expandedOrigin("right", rightFrame, rightStrip), "100% 100.0%");

  // Clamps out-of-range offsets and falls back to 50% on empty frames.
  assert.equal(
    expandedOrigin("top", { x: 0, y: 0, width: 0, height: 0 }, strip),
    "50.0% 0%",
  );
});
