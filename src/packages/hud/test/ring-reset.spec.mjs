// Run with pnpm exec playwright test src/packages/hud/test/ring-reset.spec.mjs
import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("the same snapshot restores its rings and resizes the logo across reset", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "ring-reset-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    base: "./",
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "RingFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "ring-reset-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { FormatProvider } from "@agent-hud/ui/format-context";
        import { AgentMark } from "../src/scene/AgentMark";
        import { useStripMetrics } from "../src/scene/useStripMetrics";
        import { configuredVendors, defaultHUDConfig } from "../src/model";
        const config = { ...defaultHUDConfig, mode: "simple", simpleStyle: "rings",
          simpleSize: 22, ringWidth: 1.5, showsNumbers: false, botLogos: false,
          hideExhaustedMeters: true };
        const reset = Date.parse("2030-01-01T00:00:00Z");
        Date.now = () => reset - 1;
        const snapshot = { settings: {}, providers: [], sessions: [], approvals: [], billing: [],
          quotas: [100, 100, 25].map((usedPercent, i) => ({
            vendor: "trae-cn", id: String(i), name: "test", accountId: "a",
            usedPercent, status: "normal", resetAt: i < 2 ? new Date(reset).toISOString() : null
          })) };
        const vendors = configuredVendors(snapshot, config);
        function Scene() {
          const metrics = useStripMetrics(config, vendors);
          return <div>
            <AgentMark config={config} metrics={metrics} vendor={vendors[0]}
              index={0} edge="right" dockMemory={{current:{}}} reduceMotion />
          </div>;
        }
        const root = createRoot(document.body);
        root.render(<FormatProvider setting="en" quotaDisplay="remaining"><Scene /></FormatProvider>);
        window.resetWindows = () => {
          Date.now = () => reset;
          root.render(<FormatProvider setting="en" quotaDisplay="remaining"><Scene /></FormatProvider>);
        };
      `
            : null,
      },
    ],
  });

  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });

  const rings = page.locator("svg > g > g:has(path[stroke-width])");
  const mark = page.locator("button span:has(> canvas)");
  await expect(rings).toHaveCount(1);
  await expect(mark).toHaveCSS("width", "12px");
  await page.evaluate(() => window.resetWindows());
  await expect(rings).toHaveCount(3);
  await expect(mark).toHaveCSS("width", "10px");
});
