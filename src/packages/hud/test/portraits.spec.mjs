import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});
let code;
test.beforeAll(async () => {
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: {
        entry: join(import.meta.dirname, "portrait-dock.jsx"),
        name: "PortraitDock",
        formats: ["iife"],
      },
    },
  });
  code = bundle.output[0].code;
});
test.beforeEach(async ({ page }) => {
  page.on("pageerror", (err) => {
    throw err;
  });
  await page.clock.install({ time: new Date("2026-01-01T12:00:00Z") });
  // Sample the four gaze directions before the first scheduled blink at 2s.
  await page.clock.pauseAt(new Date("2026-01-01T12:00:00.250Z"));
  await page.evaluate(() => {
    Math.random = () => 0.5;
  });
  await page.setContent("<!DOCTYPE html><body style='margin:0'></body>");
  // These specs are about the portraits, so the dock is asked for the opt-in
  // style before the bundle reads it.
  await page.evaluate(() => {
    location.hash = "monocle";
  });
  await page.addScriptTag({ content: code });
  await expect(page.locator("main canvas:visible")).toHaveCount(3);
});

// Read canvas pixels, excluding any CSS movement of the head, ring or button.
function features(locator) {
  return locator.evaluate((canvas) => {
    const { width, height } = canvas;
    const pixels = canvas
      .getContext("2d")
      .getImageData(0, 0, width, height).data;
    const monocle = canvas.parentElement.dataset.botSource === "openai";
    // The monocle's glass rim and cord are dark like its eyes, so a rectangle
    // cannot separate them. Take the dark points, group them by 8-neighbour
    // connectivity, drop single-pixel noise, and read the leftmost cluster:
    // that is the unoccluded left eye (the lens and cord sit to its right).
    // Every other portrait keeps the original whole-canvas reading.
    let x = 0,
      y = 0,
      eyes = 0,
      orange = 0,
      grey = 0,
      white = 0,
      green = 0;
    const dark = [];
    for (let i = 0; i < pixels.length; i += 4) {
      const [r, g, b, a] = pixels.subarray(i, i + 4);
      if (a < 190) continue;
      if (r > 160 && g < 155 && b < 115) orange++;
      if (r >= 40 && r < 140 && Math.abs(r - b) < 10) grey++;
      if (g > r + 55 && g > b) green++;
      if (r > 245 && g > 245 && b > 245) white++;
      const px = (i / 4) % width;
      const py = Math.floor(i / 4 / width);
      if (monocle) {
        if (r < 88 && b < 88) dark.push([px, py]);
      } else if (r > 190 && g > 190 && b > 190) {
        x += px;
        y += py;
        eyes++;
      }
    }
    if (monocle) {
      const at = (px, py) => px + "," + py;
      const points = new Set(dark.map(([px, py]) => at(px, py)));
      const seen = new Set();
      let best = null;
      for (const [px, py] of dark) {
        if (seen.has(at(px, py))) continue;
        const cluster = [[px, py]];
        seen.add(at(px, py));
        for (let head = 0; head < cluster.length; head++) {
          const [cx, cy] = cluster[head];
          for (let ox = -1; ox <= 1; ox++)
            for (let oy = -1; oy <= 1; oy++) {
              const key = at(cx + ox, cy + oy);
              if (!points.has(key) || seen.has(key)) continue;
              const [nx, ny] = key.split(",").map(Number);
              seen.add(key);
              cluster.push([nx, ny]);
            }
        }
        // A lone pixel is antialiasing, not an eye; a blinking eye still
        // reaches three.
        if (cluster.length < 2) continue;
        const cx = cluster.reduce((sum, p) => sum + p[0], 0) / cluster.length;
        if (!best || cx < best.cx) best = { cx, cluster };
      }
      if (best) {
        eyes = best.cluster.length;
        x = best.cluster.reduce((sum, p) => sum + p[0], 0);
        y = best.cluster.reduce((sum, p) => sum + p[1], 0);
      }
    }
    return {
      eyes,
      x: x / eyes,
      y: y / eyes,
      darkPixels: dark.length,
      orange,
      grey,
      white,
      green,
    };
  });
}

for (const [key, label, index] of [
  ["trae-cn", "TRAE CN", 1],
  ["trae", "TRAE", 1],
  ["openai", "Codex", 0],
]) {
  test(
    label +
      " follows nearby pointer motion in both axes, then returns to the logo",
    async ({ page }) => {
      if (key === "trae")
        await page.evaluate(() =>
          window.showDock({ trae: "TRAE", light: true }),
        );
      const mark = page.locator('[data-bot-source="' + key + '"]');
      const canvas = mark.locator("canvas");
      await expect(canvas).toBeVisible();
      expect((await mark.boundingBox()).width).toBe(21);
      const logo = await canvas.evaluate((el) => el.toDataURL());
      // The original timeline: the first direction holds 720ms, the rest 300ms
      // each, then 220ms for the 2s blink. Only the reading changed.
      const at = async (dx, dy, ms = 300) => {
        await page.mouse.move(27 + dx, 29 + 55 * index + dy);
        await page.clock.runFor(ms);
        return features(canvas);
      };
      const left = await at(-15, 0, 720);
      const right = await at(15, 0);
      const up = await at(0, -15);
      const down = await at(0, 15);
      for (const f of [left, right, up, down]) {
        expect(f.eyes).toBeGreaterThan(3);
        expect(f.green).toBe(0);
        expect(key === "openai" ? f.orange : f.grey).toBeGreaterThan(100);
      }
      expect(right.x - left.x).toBeGreaterThan(2);
      expect(down.y - up.y).toBeGreaterThan(2);
      await page.clock.runFor(220);
      const blink = await features(canvas);
      expect(blink.eyes).toBeLessThan(down.eyes);
      await page.mouse.move(180, 180);
      await page.clock.runFor(750);
      expect(await canvas.evaluate((el) => el.toDataURL())).toBe(logo);
    },
  );
}
test("working marks animate and respect both ways of requesting still logos", async ({
  page,
}) => {
  const canvases = page.locator("main canvas");
  const images = () =>
    canvases.evaluateAll((els) => els.map((el) => el.toDataURL()));
  const logos = await images();
  await page.evaluate(() => window.showDock({ working: true }));
  await page.clock.runFor(720);
  const active = await images();
  active.forEach((img, i) => expect(img).not.toBe(logos[i]));
  expect((await features(canvases.nth(0))).orange).toBeGreaterThan(160);
  expect((await features(canvases.nth(1))).grey).toBeGreaterThan(100);
  await page.mouse.move(13, 84);
  await page.clock.runFor(400);
  await page.mouse.move(180, 180);
  await page.clock.runFor(750);
  expect((await features(canvases.nth(1))).grey).toBeGreaterThan(100);
  await page.evaluate(() => window.showDock({ working: false }));
  await page.clock.runFor(750);
  expect(await images()).toEqual(logos);
  await page.evaluate(() => window.showDock({ working: true }));
  await page.clock.runFor(750);
  await page.evaluate(() => window.showDock({ bots: false }));
  await page.mouse.move(13, 84);
  await page.clock.runFor(800);
  expect(await images()).toEqual(logos);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(() => window.showDock({ bots: true }));
  await page.clock.runFor(800);
  expect(await images()).toEqual(logos);
});

test("an ignored question clears and Codex returns to its white logo without a pointer move", async ({
  page,
}) => {
  const mark = page.locator('[data-bot-source="openai"]');
  const canvas = mark.locator("canvas");
  const pixels = () => canvas.evaluate((el) => el.toDataURL());
  const logo = await pixels();
  await page.evaluate(() => window.showDock({ codexLook: "question" }));
  await page.clock.runFor(1200);
  await expect(mark).toHaveAttribute("data-bot-state", "question");
  expect((await features(canvas)).orange).toBeGreaterThan(100);
  await page.evaluate(() => window.showDock({ codexLook: "idle" }));
  await page.clock.runFor(1000);
  await expect(mark).toHaveAttribute("data-bot-state", "idle");
  expect(await pixels()).toBe(logo);
  const idle = await features(canvas);
  expect(idle.white).toBeGreaterThan(40);
  expect(idle.green).toBe(0);
  await page.evaluate(() => window.showDock({ light: true }));
  await expect(canvas).toBeVisible();
  await page.clock.runFor(750);
  const light = await features(canvas);
  // Count every stroke of the dark logo on a light background.
  expect(light.darkPixels).toBeGreaterThan(40);
  expect(light.white).toBe(0);
  expect(light.green).toBe(0);
});

test("both idle portraits visit at random, then settle back to logos", async ({
  page,
}) => {
  const canvases = page.locator("main canvas");
  const logos = await canvases.evaluateAll((els) =>
    els.map((el) => el.toDataURL()),
  );
  // Exercise the actual idle timer, without pointer events or a running session.
  const seen = [false, false];
  for (let i = 1; i <= 42; i++) {
    await page.clock.runFor(1000);
    if (i < 20 || i >= 41) {
      const idle = await canvases.evaluateAll((els) =>
        els.slice(0, 2).map((el) => el.toDataURL()),
      );
      expect(idle).toEqual(logos.slice(0, 2));
    } else {
      seen[0] ||= (await features(canvases.nth(0))).orange > 160;
      seen[1] ||= (await features(canvases.nth(1))).grey > 100;
    }
  }
  expect(seen).toEqual([true, true]);
  await page.mouse.move(20, 84);
  await page.clock.runFor(750);
  expect(await canvases.nth(0).evaluate((el) => el.toDataURL())).toBe(logos[0]);
  expect((await features(canvases.nth(1))).grey).toBeGreaterThan(100);
});
