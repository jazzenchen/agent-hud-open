import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

async function mountEmptyHUD(page, initialPanelOpen = false) {
  const entry = join(import.meta.dirname, "empty-hud-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "EmptyHudFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "empty-hud-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { FormatProvider } from "@agent-hud/ui/format-context";
        import { snapshotWith } from "@agent-hud/protocol/test-fixtures";
        import { HUDScene, defaultHUDConfig } from "../src/HUDScene";

        function Fixture() {
          const [edge, setEdge] = React.useState("top");
          window.setHudEdge = setEdge;
          const snapshot = React.useMemo(() => snapshotWith({}), []);
          const config = React.useMemo(
            () => ({
              ...defaultHUDConfig,
              edge,
              hoverDelayMs: 0,
              animations: false,
            }),
            [edge],
          );
          return (
            <FormatProvider setting="en" quotaDisplay="consumed">
              <div style={{ width: 960, height: 480, position: "relative" }}>
                <HUDScene
                  snapshot={snapshot}
                  config={config}
                  width={960}
                  height={480}
                  panelCommand={
                    window.initialPanelOpen
                      ? { open: true, sequence: 1 }
                      : undefined
                  }
                />
              </div>
            </FormatProvider>
          );
        }
        createRoot(document.body).render(<Fixture />);
      `
            : null,
      },
    ],
  });
  await page.setViewportSize({ width: 980, height: 520 });
  await page.setContent("<!doctype html><body style='margin:0'></body>");
  await page.evaluate((open) => {
    window.initialPanelOpen = open;
  }, initialPanelOpen);
  await page.addScriptTag({ content: bundle.output[0].code });
}

test("empty-data HUD with initial defaultHUDConfig renders a non-zero resting strip and expands on hover", async ({
  page,
}) => {
  await mountEmptyHUD(page, false);
  const strip = page.locator(".hud-resting-strip");
  await expect(strip).toHaveCount(1);
  const box = await strip.boundingBox();
  expect(box).not.toBeNull();
  expect(box.width).toBeGreaterThan(0);
  expect(box.height).toBeGreaterThan(0);

  await strip.hover();
  await expect(page.locator(".hud-expanded-surface")).toBeVisible();
});

test("initial-mount panelCommand opens an empty-data HUD without being collapsed by layout initialization", async ({
  page,
}) => {
  await mountEmptyHUD(page, true);
  await expect(page.locator(".hud-expanded-surface")).toBeVisible();

  await page.evaluate(() => window.setHudEdge("right"));
  await expect(page.locator(".hud-expanded-surface")).toBeHidden();
});
