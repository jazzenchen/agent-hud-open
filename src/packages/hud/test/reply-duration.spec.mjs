// Run with pnpm exec playwright test src/packages/hud/test/reply-duration.spec.mjs
import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("a reply card gives a turn under a minute in seconds", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "reply-duration-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "ReplyFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "reply-duration-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { CompletionAlertView } from "../src/alerts/CompletionAlertView";
        const end = Date.parse("2026-12-19T10:00:00Z");
        createRoot(document.body).render([45, 59.9, 60, 3900].map((seconds) => (
          <CompletionAlertView key={seconds} dismiss={() => {}} botLogos={false}
            snapshot={{ sessions: [] }}
            event={{ id: String(seconds), kind: "completion", source: "codex",
              startedAt: new Date(end - seconds * 1000).toISOString(),
              at: new Date(end).toISOString() }} />
        )));
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  await expect(page.locator("article time + span")).toHaveText([
    "45s",
    "59s",
    "1m",
    "1h05m",
  ]);
});
