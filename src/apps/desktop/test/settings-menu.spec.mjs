import { expect, test } from "@playwright/test";
import { join } from "node:path";
import { build } from "vite";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("closing a Settings menu releases the page even without an animation event", async ({
  page,
}) => {
  const root = join(import.meta.dirname, "..");
  const entry = join(root, "menu-fixture.jsx");
  const [bundle] = await build({
    root,
    logLevel: "error",
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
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
        import { createRoot } from "react-dom/client";
        import { useState } from "react";
        import { Menu } from "@agent-hud/app/extension";
        import "@agent-hud/app/styles.css";
        function Fixture() {
          const [agent, select] = useState("a");
          return <Menu label="Agent" value={agent} change={select}
            options={[["a", "Claude Code"], ["b", "Antigravity"]]} />;
        }
        createRoot(document.querySelector("main")).render(<Fixture />);
      `
            : null,
      },
    ],
  });

  await page.setContent("<!doctype html><button>General</button><main></main>");
  for (const file of bundle.output) {
    if (file.fileName.endsWith(".css"))
      await page.addStyleTag({ content: file.source });
  }
  await page.addScriptTag({
    content: bundle.output.find((f) => f.isEntry).code,
  });
  await page.evaluate(() => {
    // WebKit can leave the dismissed listbox mounted, blocking the sidebar.
    for (const event of ["animationend", "animationcancel"]) {
      document.addEventListener(
        event,
        (e) => e.stopImmediatePropagation(),
        true,
      );
    }
  });
  const agent = page.getByRole("combobox", { name: "Agent" });
  for (const name of ["Antigravity", "Claude Code"]) {
    await agent.click();
    await page.getByRole("option", { name }).click();
    await expect(page.locator('[role="listbox"]')).toHaveCount(0);
    await expect(agent).toHaveText(name);
    await page.getByRole("button", { name: "General" }).click();
  }
});
