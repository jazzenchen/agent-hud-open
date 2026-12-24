import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Menu keeps the open options until it is reopened", async ({ page }) => {
  const entry = join(import.meta.dirname, "menu-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "MenuFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "menu-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
        import { Menu } from "../src/settings/SettingsControls";
        function Fixture() {
          const [changed,set]=React.useState(false);
          window.updateRows=()=>set(true);
          return <TooltipProvider><Menu label="Agent" value="a" options={changed ? [["a","A"],["c","C"]] : [["a","A"],["b","B"]]} /></TooltipProvider>
        }
        createRoot(document.body).render(<Fixture/>);
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const trigger = page.getByRole("combobox");
  await trigger.click();
  const rows = page.getByRole("option");
  await expect(rows).toHaveText(["A", "B"]);
  await page.evaluate(() => window.updateRows());
  await page.waitForFunction(
    () => document.querySelector('[role="combobox"]') !== null,
  );
  await page.evaluate(
    () =>
      new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
  await expect(rows).toHaveText(["A", "B"]);
  await page.keyboard.press("Escape");
  await trigger.click();
  await expect(rows).toHaveText(["A", "C"]);
});
