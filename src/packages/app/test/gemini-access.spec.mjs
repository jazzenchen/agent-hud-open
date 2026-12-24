import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Gemini only requests Accessibility after confirmation and saves both features together", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "gemini-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "GeminiFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "gemini-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
        import { GeminiAccess } from "../src/settings/brands/GeminiAccess";
        window.prompts = [];
        window.saved = [];
        window.__TAURI_INTERNALS__ = {invoke: async (method, args) => {
          if(method !== "native_gemini_accessibility") throw new Error(method);
          window.prompts.push(args.prompt);
          return !!window.trusted;
        }};
        function Fixture() {
          const [enabled, set] = React.useState(false);
          return <TooltipProvider><GeminiAccess enabled={enabled} active save={async on=>{ window.saved.push(on); set(on); }}/></TooltipProvider>;
        }
        createRoot(document.body).render(<Fixture/>);
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const toggle = page.getByRole("switch", { includeHidden: true });
  await expect(toggle).not.toBeChecked();
  await toggle.click();
  await expect(page.getByRole("dialog")).toContainText("across apps");
  await page.getByRole("button", { name: "Cancel" }).click();
  expect(await page.evaluate(() => window.prompts)).toEqual([]);
  await toggle.click();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("dialog")).toContainText("Privacy & Security");
  expect(await page.evaluate(() => window.saved)).toEqual([]);
  // Returning without a grant keeps the dialog open and never re-prompts.
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect
    .poll(() => page.evaluate(() => window.prompts))
    .toEqual([true, false]);
  await expect(page.getByRole("dialog")).toContainText("automatically");
  await expect(toggle).not.toBeChecked();
  await page.evaluate(() => {
    window.trusted = true;
    window.dispatchEvent(new Event("focus"));
  });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(toggle).toBeChecked();
  await expect(page.getByText(/Usage limits/)).toBeVisible();
  await page.evaluate(() => {
    window.trusted = false;
    window.dispatchEvent(new Event("focus"));
  });
  await expect(page.getByRole("status")).toContainText("Accessibility");
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  expect(await page.evaluate(() => window.saved)).toEqual([true, false]);
  // Closing the waiting dialog also withdraws the opt-in.
  await toggle.click();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("dialog")).toContainText("automatically");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.evaluate(() => {
    window.trusted = true;
    window.dispatchEvent(new Event("focus"));
  });
  await expect(toggle).not.toBeChecked();
  expect(await page.evaluate(() => window.saved)).toEqual([true, false]);
  expect(await page.evaluate(() => window.prompts.filter(Boolean))).toEqual([
    true,
    true,
  ]);
});
