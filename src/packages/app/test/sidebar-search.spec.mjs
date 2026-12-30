import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("the Settings filter leaves confirmation and cancellation to the IME", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "sidebar-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "SidebarFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "sidebar-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React, {useState} from "react";
        import {createRoot} from "react-dom/client";
        import {SidebarSearch} from "../src/settings/SidebarSearch";
        function Demo() {
          const [q, search] = useState("");
          const [page, open] = useState("");
          const [mac, toggle] = useState(false);
          return <>
            <SidebarSearch value={q} onChange={search} onSubmit={() => open(q)} mac={mac} t={s=>s} />
            <output>{page}</output>
            <button onClick={()=>toggle(true)}>Mac</button>
          </>;
        }
        createRoot(document.body).render(<Demo/>);
      `
            : null,
      },
    ],
  });
  await page.addScriptTag({ content: bundle.output[0].code });
  const input = page.getByRole("searchbox");
  await expect(input).toBeVisible();
  await page.keyboard.press("Control+k");
  await expect(input).toBeFocused();
  await input.fill("额度");
  for (const key of ["Enter", "Escape"]) {
    const handled = await input.evaluate(
      (el, key) =>
        !el.dispatchEvent(
          new KeyboardEvent("keydown", {
            key,
            isComposing: true,
            bubbles: true,
            cancelable: true,
          }),
        ),
      key,
    );
    expect(handled).toBe(false);
    await expect(input).toHaveValue("额度");
    await expect(input).toBeFocused();
    await expect(page.locator("output")).toBeEmpty();
  }
  await input.press("Enter");
  await expect(page.locator("output")).toHaveText("额度");
  await input.press("Escape");
  await expect(input).toHaveValue("");
  await expect(input).not.toBeFocused();
  await page.getByRole("button", { name: "Mac" }).click();
  await page.keyboard.press("Meta+k");
  await expect(input).toBeFocused();
});
