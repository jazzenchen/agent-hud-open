import { test } from "node:test";
import assert from "node:assert/strict";
import {
  dragToHost,
  geometryToPage,
  notchInCanvas,
  pageZoom,
  pointerToPage,
  rectToHost,
} from "../src/lib/hud-units.ts";
import type { NativeHUDGeometry } from "../src/lib/use-hud-geometry.ts";

type Rect = { x: number; y: number; width: number; height: number };
const windows = {
  coordinateSpace: "monitor-scaled-physical-top-left",
} as const;

// agent-hud-open #189, measured on Windows 11 at display scale 100% and text
// size 125%: the guide card (272 CSS px) drawn at screen x 562–901, its Next
// button at 810–880 and × at 860–880, but clicks taken only at 516–784.
// Both fit a canvas whose left edge is at screen x 332, the page drawn 1.25×.
const canvasX = 332;
const ratio = 1.25;
const fromScreen = (x0: number, x1: number): Rect => ({
  x: (x0 - canvasX) / ratio,
  y: 20,
  width: (x1 - x0) / ratio,
  height: 30,
});
const card = { ...fromScreen(562, 902), height: 200 };
const next = fromScreen(810, 880);
const close = fromScreen(860, 880);

/** The host's hit test (`input.rs`): the pointer over the display scale, from
 * the canvas's corner. */
const units = 1;
const hit = (regions: Rect[], screenX: number, screenY = 120) => {
  const x = screenX / units - canvasX;
  const y = screenY / units;
  return regions.some(
    (r) => x >= r.x && y >= r.y && x < r.x + r.width && y < r.y + r.height,
  );
};

test("at text size 125% a CSS pixel covers 1.25 of the host's points", () => {
  assert.equal(pageZoom(1.25, { ...windows, scaleFactor: 1 }), 1.25);
  // Display 150% with text 125%.
  assert.equal(pageZoom(1.875, { ...windows, scaleFactor: 1.5 }), 1.25);
});

test("wherever the host and the page agree, the zoom is exactly 1", () => {
  assert.equal(pageZoom(1, { ...windows, scaleFactor: 1 }), 1);
  assert.equal(pageZoom(1.25, { ...windows, scaleFactor: 1.25 }), 1);
  assert.equal(pageZoom(2, { ...windows, scaleFactor: 2 }), 1);
  // macOS works in global points: a pixel ratio never zooms it.
  const mac = { coordinateSpace: "global-logical-top-left" } as const;
  assert.equal(pageZoom(2, { ...mac, scaleFactor: 2 }), 1);
  assert.equal(pageZoom(1, { ...mac, scaleFactor: 2 }), 1);
  // A ratio that cannot be read changes nothing.
  assert.equal(pageZoom(Number.NaN, { ...windows, scaleFactor: 1 }), 1);
  assert.equal(pageZoom(1.25, { ...windows, scaleFactor: 0 }), 1);
});

test("the guide's Next and × take clicks where they are drawn (#189)", () => {
  const before = [card];
  // The report: clicks only at 516–784, Next and × outside.
  assert.equal(hit(before, 520), true);
  assert.equal(hit(before, 845), false);
  assert.equal(hit(before, 870), false);

  const zoom = pageZoom(ratio, { ...windows, scaleFactor: 1 });
  const regions = [rectToHost(card, zoom)];
  for (const x of [565, 812, 845, 870, 898])
    assert.equal(hit(regions, x), true);
  // Beside the card, clicks still reach the window underneath.
  for (const x of [540, 560, 905, 1000]) assert.equal(hit(regions, x), false);

  // The page sees the pointer on the button it is drawn over.
  const pointer = pointerToPage(
    {
      inside: true,
      point: { x: 845 - canvasX, y: 30 },
      buttons: 1,
      altKey: false,
      ctrlKey: false,
      metaKey: false,
      shiftKey: false,
    },
    zoom,
  );
  const point = pointer.point!;
  assert.ok(point.x >= next.x && point.x <= next.x + next.width);
  const onClose = pointerToPage(
    { ...pointer, point: { x: 870 - canvasX, y: 30 } },
    zoom,
  ).point!;
  assert.ok(onClose.x >= close.x && onClose.x <= close.x + close.width);
});

const geometry: NativeHUDGeometry = {
  screenId: "monitor:0",
  monitorIndex: 0,
  scaleFactor: 1,
  coordinateSpace: "monitor-scaled-physical-top-left",
  screen: { x: 0, y: 0, width: 1920, height: 1200 },
  menuBarHeight: 24,
  hasNotch: false,
  notch: null,
  canvas: { x: canvasX, y: 0, width: 1256, height: 1080 },
  notchInViewport: null,
  placementConstrained: false,
};

test("the canvas is laid out as wide as the window the host made", () => {
  const page = geometryToPage(geometry, 1.25);
  assert.deepEqual(page.canvas, {
    x: canvasX / 1.25,
    y: 0,
    width: 1256 / 1.25,
    height: 1080 / 1.25,
  });
  assert.deepEqual(page.screen, { x: 0, y: 0, width: 1536, height: 960 });
  assert.equal(page.menuBarHeight, 24 / 1.25);
  assert.equal(page.scaleFactor, 1);
  // Back across, the page's own sizes are the host's again.
  const back = rectToHost(page.canvas, 1.25);
  for (const key of ["x", "y", "width", "height"] as const)
    assert.ok(Math.abs(back[key] - geometry.canvas[key]) < 1e-9);
});

test("a drag's pickup crosses in points, its grip unchanged", () => {
  const args = {
    mode: "simple" as const,
    edge: "top" as const,
    strip: { x: 400, y: 0, width: 320, height: 40 },
    pointer: { x: 480, y: 20 },
    runs: { horizontal: 320, vertical: 180 },
    chosenMode: "simple" as const,
  };
  const host = dragToHost(args, 1.25);
  assert.deepEqual(host.strip, { x: 500, y: 0, width: 400, height: 50 });
  assert.deepEqual(host.pointer, { x: 600, y: 25 });
  assert.deepEqual(host.runs, { horizontal: 400, vertical: 225 });
  const grip = (a: Pick<typeof args, "pointer" | "strip">) =>
    (a.pointer.x - a.strip.x) / a.strip.width;
  assert.equal(grip(host), grip(args));
});

test("at zoom 1 nothing is converted", () => {
  assert.equal(geometryToPage(geometry, 1), geometry);
  assert.equal(rectToHost(card, 1), card);
  const args = {
    mode: "notch" as const,
    edge: "top" as const,
    strip: card,
    pointer: { x: 1, y: 2 },
    runs: { horizontal: 3, vertical: 4 },
    chosenMode: "notch" as const,
  };
  assert.equal(dragToHost(args, 1), args);
  const pointer = {
    inside: true,
    point: { x: 3, y: 4 },
    buttons: 0,
    altKey: null,
    ctrlKey: null,
    metaKey: null,
    shiftKey: null,
  };
  assert.equal(pointerToPage(pointer, 1), pointer);
});

// Measured on Ubuntu 24.04, XFCE (X11) at 1920x1080 with its 27 px top panel:
// the Notch HUD's 940 px canvas sits at x=490 in the work area, y=27.
test("the notch stand-in sits at the screen's centre, below a top panel", () => {
  const geometry = {
    notchInViewport: null,
    screen: { x: 0, y: 0, width: 1920, height: 1080 },
    canvas: { x: 490, y: 27, width: 940, height: 1053 },
    menuBarHeight: 24,
  };
  const notch = notchInCanvas(geometry);
  assert.deepEqual(notch, { x: 370, y: 0, width: 200, height: 24 });
  assert.equal(geometry.canvas.x + notch.x + notch.width / 2, 960);
});

test("a canvas at the screen's top keeps the stand-in at the top", () => {
  const notch = notchInCanvas({
    notchInViewport: null,
    screen: { x: 1920, y: 0, width: 2560, height: 1440 },
    canvas: { x: 2730, y: 0, width: 940, height: 1440 },
    menuBarHeight: 24,
  });
  assert.deepEqual(notch, { x: 370, y: 0, width: 200, height: 24 });
});

test("a real notch wins over the stand-in", () => {
  const real = { x: 300, y: 0, width: 185, height: 32 };
  const notch = notchInCanvas({
    notchInViewport: real,
    screen: { x: 0, y: 0, width: 1512, height: 982 },
    canvas: { x: 286, y: 0, width: 940, height: 982 },
    menuBarHeight: 32,
  });
  assert.equal(notch, real);
});
