import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});
test("Hooks & Plugins inspects on open, confirms removal and leaves paused agents out of repair", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "hooks-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "HooksFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "hooks-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
 import React from "react";
 import {createRoot} from "react-dom/client";
 import {HooksSettings} from "../src/settings/HooksSettings";
 import {sidebarPages} from "../src/settings/pages";
 window.pages=sidebarPages([],x=>x,"en").map(p=>p.id);
 const rows=["Claude","Codex"].map((name,i)=>({name,id:name.toLowerCase(),here:true,active:true,paused:false,items:[{kind:"hooks",label:"Stop",present:!i,path:"/fixture/settings.json",content:"sample command"}]}));
 window.calls=[];
 window.__TAURI_INTERNALS__={invoke:async(_,params)=>{
 window.calls.push(params.action);
 if(params.action==="inspect")return structuredClone(rows);
 const a=rows.find(a=>a.id===params.brand);
 a.paused=params.action==="restore";
 a.items[0].present=!a.paused;
 return null;
 }};
 createRoot(document.body).render(<HooksSettings snapshot={{settings:{}}}/>);
 `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const button = (name) => page.getByRole("button", { name, exact: true });
  await page.addStyleTag({
    path: join(import.meta.dirname, "../src/settings/settings.css"),
  });
  const claude = page.getByRole("button", { name: /Claude/i });
  await expect(claude).toHaveAttribute("aria-expanded", "false");
  await expect(claude).toContainText("Healthy");
  await expect(page.getByText("Custom agents")).toHaveCount(0);
  await expect(page.getByText("Custom plugins")).toHaveCount(0);
  await expect(button("Repair")).toHaveCount(1);
  await expect(button("Remove integration")).toHaveCount(0);
  await claude.click();
  await expect(claude).toHaveAttribute("aria-expanded", "true");
  await page.getByText("View contents").click();
  await expect(page.getByText("sample command")).toBeVisible();
  expect(
    await page.evaluate(() => window.pages[window.pages.indexOf("agents") + 1]),
  ).toBe("hooks-settings");
  await button("Remove integration").first().click();
  await button("Cancel").click();
  expect(await page.evaluate(() => window.calls)).toEqual(["inspect"]);
  await button("Remove integration").first().click();
  await page
    .getByRole("status")
    .getByRole("button", { name: "Remove integration" })
    .click();
  await expect(button("Resume")).toBeEnabled();
  await button("Repair all").click();
  await page
    .getByRole("status")
    .filter({ hasText: "Codex" })
    .getByRole("button", { name: "Repair all" })
    .click();
  await expect(button("Resume")).toBeEnabled();
  await expect(button("Repair all")).toHaveCount(0);
  await button("Remove all integrations").click();
  await expect(
    page.getByRole("status").filter({ hasText: "Codex" }),
  ).not.toContainText("Claude");
  await button("Cancel").click();
  await button("Resume").click();
  await page
    .getByRole("status")
    .getByRole("button", { name: "Resume" })
    .click();
  await expect(claude).toContainText("Healthy");
  await expect(button("Repair")).toHaveCount(0);
  expect(await page.evaluate(() => window.calls)).toEqual([
    "inspect",
    "restore",
    "inspect",
    "repair",
    "inspect",
    "repair",
    "inspect",
  ]);
});
