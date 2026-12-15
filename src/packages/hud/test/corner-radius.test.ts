import { test } from "node:test";
import assert from "node:assert/strict";
import {
  CORNER_RADIUS_MAX,
  dockCornerRadius,
  panelCornerRadius,
} from "../src/corners.ts";
import { notchTabRadius } from "../src/scene/rest-style.ts";

test("the panel keeps its 26-point corners until its look sets its own", () => {
  assert.equal(panelCornerRadius({}), 26);
  assert.equal(panelCornerRadius({ panelSurface: {} }), 26);
  assert.equal(panelCornerRadius({ panelSurface: { cornerRadius: 0 } }), 0);
  assert.equal(panelCornerRadius({ panelSurface: { cornerRadius: 12 } }), 12);
  assert.equal(
    panelCornerRadius({ panelSurface: { cornerRadius: 500 } }),
    CORNER_RADIUS_MAX,
  );
});

test("a Floating dock's corners follow its Size until its look sets its own", () => {
  assert.equal(dockCornerRadius({ simpleSize: 26 }), 19);
  assert.equal(dockCornerRadius({ simpleSize: 60 }), 44);
  assert.equal(
    dockCornerRadius({ simpleSize: 26, hudSurface: { cornerRadius: 4 } }),
    4,
  );
  assert.equal(
    dockCornerRadius({ simpleSize: 26, hudSurface: { cornerRadius: 0 } }),
    0,
  );
});

test("a notch dragged out rounds its far side by the HUD's corners, at most half its thickness", () => {
  const across = { width: 120, height: 30 };
  assert.equal(notchTabRadius("top", across), 10);
  assert.equal(notchTabRadius("top", across, 3), 3);
  assert.equal(notchTabRadius("top", across, 0), 0);
  assert.equal(notchTabRadius("bottom", across, 40), 15);
  assert.equal(notchTabRadius("left", { width: 24, height: 120 }, 40), 12);
});
