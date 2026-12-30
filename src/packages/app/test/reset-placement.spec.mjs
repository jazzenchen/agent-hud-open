import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Reset HUD style and Undo preserve a free drop without overriding the shared style", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "reset-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "ResetFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "reset-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import {createRoot} from "react-dom/client";
        import {ResetStyleRows} from "../src/settings/display/ResetRows";
        import {getScreenHUDConfig, hasHUDStyleOverrides} from "../src/lib/hud-config-store";
        const own = { floatingPosition: { x: 0.22, y: 0.83 } };
        const store = { version: 3, global: {}, screens: { side: own } };
        const screen = { id: "side", monitorIndex: 0, notch: null, floatingDrag: true };
        window.patches = [];
        createRoot(document.body).render(<ResetStyleRows
          config={getScreenHUDConfig(store, screen)}
          update={patch => window.patches.push(patch)}
          t={s => s}
          hasHudOverrides={hasHUDStyleOverrides(own, false)}
        />);
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const row = page
    .locator(".settings-row")
    .filter({ hasText: "Reset HUD style" });
  await row.getByRole("button", { name: "Reset" }).click();
  await expect(page.getByText("Follow All screens")).toHaveCount(0);
  await row.getByRole("button", { name: "Undo" }).click();
  const [reset, undo] = await page.evaluate(() => window.patches);
  expect(reset).toMatchObject({
    edge: "top",
    offset: 0.5,
    floatingPosition: null,
  });
  expect(undo.floatingPosition).toEqual({ x: 0.22, y: 0.83 });
});
