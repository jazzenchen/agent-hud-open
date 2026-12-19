// Run with pnpm exec playwright test src/packages/hud/test/token-chart.spec.mjs
import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("returning to 24h during exit restores every nonempty bar", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "chart-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "ChartFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "chart-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { PanelServicesProvider } from "../src/PanelContext";
        import { SourceTokenChart } from "../src/panel/TokenChartSection";
        const services = { async query(_, query) {
          const length = query.bucketMinutes === 30 ? 48 : 7;
          return {
            query, available: {models: [{id: "a"}]}, coverage: {},
            totals: {selectedTokens: Math.min(length, 8) * 100},
            buckets: Array.from({length}, (_, i) => ({
              timestamp: new Date(Date.parse(query.from) + i * query.bucketMinutes * 60000).toISOString(),
              selectedTokens: i < 8 ? 100 : 0, models: {a: i < 8 ? 100 : 0}
            }))
          };
        }};
        createRoot(document.body).render(
          <PanelServicesProvider value={services}>
            <SourceTokenChart light={false} snapshot={{generatedAt:"2026-12-19T10:00:00Z", timeline:[]}} />
          </PanelServicesProvider>
        );
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const bars = page.locator(".hud-source-token-histogram > div > div");
  const heights = () =>
    bars.evaluateAll((nodes) => nodes.map((n) => n.offsetHeight));
  await expect(bars).toHaveCount(48);
  await expect
    .poll(() => bars.first().evaluate((n) => n.style.height))
    .toBe("95%");
  const before = await heights();
  expect(before.filter(Boolean)).toHaveLength(8);
  await page.getByRole("button", { name: "7d" }).click();
  // Interrupt the exit while the original columns still exist.
  await page.waitForFunction(
    () => {
      const bars = document.querySelectorAll(
        ".hud-source-token-histogram > div",
      );
      return (
        bars.length > 48 &&
        [...bars].some((n) => Number(getComputedStyle(n).opacity) < 0.7)
      );
    },
    null,
    { timeout: 3000 },
  );
  await page
    .getByRole("button", { name: "24h" })
    .evaluate((button) => button.click());
  await expect(bars).toHaveCount(48);
  await expect.poll(heights).toEqual(before);
});
