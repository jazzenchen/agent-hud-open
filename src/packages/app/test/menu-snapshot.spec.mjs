import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

async function mountMenu(page, long = false) {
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
          const rows = window.longMenu
            ? Array.from({length:50}, (_,i) => [String(i), "Agent "+i])
            : changed ? [["a","A"],["c","C"]] : [["a","A"],["b","B"]];
          return <TooltipProvider>
            <Menu label="Agent" value={window.longMenu ? "22" : "a"} options={rows}
              change={value => window.choice = { value, changed }} />
            {changed && <span>Updated</span>}
          </TooltipProvider>
        }
        createRoot(document.body).render(<Fixture/>);
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.evaluate((long) => (window.longMenu = long), long);
  await page.addScriptTag({ content: bundle.output[0].code });
}

test("Menu keeps the open options until it is reopened", async ({ page }) => {
  await mountMenu(page);
  const trigger = page.getByRole("combobox");
  await trigger.click();
  const rows = page.getByRole("option");
  await expect(rows).toHaveText(["A", "B"]);
  await page.evaluate(() => window.updateRows());
  await expect(page.getByText("Updated")).toBeAttached();
  await expect(rows).toHaveText(["A", "B"]);
  await page.keyboard.press("Escape");
  await trigger.click();
  await expect(rows).toHaveText(["A", "C"]);
});

test("an open menu stays scrolled away from its selection across snapshots", async ({
  page,
}) => {
  await page.setViewportSize({ width: 800, height: 360 });
  await mountMenu(page, true);
  await page.getByRole("combobox").click();
  const viewport = page.locator("[data-radix-select-viewport]");
  const top = () => viewport.evaluate((el) => el.scrollTop);
  await expect.poll(top).toBeGreaterThan(150);
  const before = await viewport.evaluate((el) => {
    el.scrollTop -= 120;
    return el.scrollTop;
  });
  await page.evaluate(() => window.updateRows());
  await expect(page.getByText("Updated")).toBeAttached();
  expect(await top()).toBe(before);
  await page.keyboard.press("End");
  await expect(page.getByRole("option", { name: "Agent 49" })).toBeFocused();
  await page.keyboard.press("Enter");
  expect(await page.evaluate(() => window.choice)).toEqual({
    value: "49",
    changed: true,
  });
});
