// Run with pnpm exec playwright test src/packages/app/test/turn-duration.spec.mjs
import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("a picked turn under a minute shows its seconds", async ({ page }) => {
  const entry = join(import.meta.dirname, "turn-duration-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "TurnFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "turn-duration-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { FormatProvider } from "@agent-hud/ui/format-context";
        import { TurnPanel } from "../src/sessions/TurnPanel";
        import { themeFor } from "../src/sessions/SessionTheme";
        const start = Date.parse("2026-12-19T10:00:00Z");
        const turn = (seconds) => ({
          id: String(seconds), index: 1, input: 1, output: 1, cache: 0,
          context: null, message: null, callCount: 2, calls: [],
          timestamp: new Date(start).toISOString(),
          end: new Date(start + seconds * 1000).toISOString(),
        });
        createRoot(document.body).render(
          <FormatProvider setting="en" quotaDisplay="consumed">
            {[45, 59.9, 60, 3900].map((seconds) => (
              <TurnPanel key={seconds} entry={turn(seconds)} detail={{}}
                byPrompt theme={themeFor(true, "en")} />
            ))}
          </FormatProvider>
        );
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  await expect(page.getByText("2 calls")).toHaveText([
    "2 calls · 45s",
    "2 calls · 59s",
    "2 calls · 1m",
    "2 calls · 1h05m",
  ]);
});
