import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  timezoneId: "UTC",
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Today, the heatmap and 7 days reuse the same quota history without dimming agent cards", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "statistics-range-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "StatisticsFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "statistics-range-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { quota, snapshotWith } from "@agent-hud/protocol/test-fixtures";
        import { FormatProvider } from "@agent-hud/ui/format-context";
        import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
        import Statistics from "../src/Statistics";
        const windowQuota = quota({ vendor: "claude" });
        const snapshot = snapshotWith({ quotas: [windowQuota] });
        const totals = {
          selectedTokens: 10, cost: null,
          tokens: { input: 10, output: 0, reasoning: 0, cacheRead: 0, cacheWrite: 0 },
        };
        window.spans = [];
        async function action(method, query) {
          if (method === "quota_history") {
            window.spans.push(query.from);
            if (window.hold) await new Promise(resolve => window.release = resolve);
            return { agents: [{ id: "claude", name: "Claude" }],
              windows: [{ ...windowQuota, resets: [], segments: [] }] };
          }
          if (method === "plan_value") return { accounts: [] };
          if (method !== "statistics") throw Error(method);
          return {
            query, dataRevision: 1, totals, coverage: { state: "complete" },
            providers: [{ ...totals, id: "codex", name: "Codex", models: [],
              topSessions: [], series: [10] }],
            buckets: [{ ...totals, timestamp: query.from, models: {} }],
            available: { providers: [], models: [] }, planUse: [], models: [], recent: [],
          };
        }
        createRoot(document.body).render(
          <FormatProvider setting="en" quotaDisplay="consumed">
            <TooltipProvider><Statistics snapshot={snapshot} light action={action} /></TooltipProvider>
          </FormatProvider>
        );
      `
            : null,
      },
    ],
  });
  await page.clock.install({ time: new Date("2026-11-04T10:00:00Z") });
  await page.clock.pauseAt(new Date("2026-11-04T10:01:00Z"));
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const tab = (name) => page.getByRole("tab", { name, exact: true });
  const cards = page.locator(".stats-agent-grid .stats-block");
  const loading = page.locator(".stats-dashboard .stats-loading");
  await expect(cards).toHaveCount(2);
  const today = page
    .getByRole("img", { name: "Tokens per day" })
    .locator("rect")
    .last();
  for (const pick of [
    tab("7 days"),
    tab("Today"),
    today,
    tab("Today"),
    tab("7 days"),
  ]) {
    await pick.click();
    // Advance past the delayed loading indicator, with no background refresh.
    await page.clock.runFor(250);
    await expect(loading).toHaveCount(0);
  }
  expect(await page.evaluate(() => window.spans)).toEqual([
    "2026-10-06T00:00:00.000Z",
    "2026-10-29T00:00:00.000Z",
  ]);

  // A genuinely different span must still request history and wait for it.
  await page.evaluate(() => (window.hold = true));
  await tab("30 days").click();
  await page.clock.runFor(250);
  await expect(page.locator(".stats-agent-grid .stats-loading")).toHaveCount(2);
  await page.evaluate(() => window.release());
  await expect(loading).toHaveCount(0);
  expect(await page.evaluate(() => window.spans.at(-1))).toBe(
    "2026-10-06T00:00:00.000Z",
  );
});
