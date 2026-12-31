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
 import {openSettingsSteps} from "../src/guide/steps";
 window.guideStep=openSettingsSteps.find(step=>step.page==="hooks-settings");
 import {HooksSettings} from "../src/settings/HooksSettings";
 import {sidebarPages} from "../src/settings/pages";
 window.pages=sidebarPages([],x=>x,"en").map(p=>p.id);
 const rows=["Claude","Codex"].map((name,i)=>({name,id:name.toLowerCase(),here:true,active:true,paused:false,items:[{kind:"hooks",label:"Stop",present:!i,path:"/fixture/settings.json",content:"sample command"}]}));
 rows.push({name:"WorkBuddy",id:"workbuddy",here:false,active:true,paused:false,items:[{kind:"hooks",present:true}]});
 window.calls=[];
 window.__TAURI_INTERNALS__={invoke:async(_,params)=>{
 window.calls.push(params.action);
 if(params.action==="inventory")return rows.map(({name,id,here})=>({name,id,here}));
 const a=rows.find(a=>a.id===params.brand);
 if(params.action==="inspect"){
   if(a.id==="claude" && !window.ready)await new Promise(resolve=>window.finish=()=>{window.ready=true;resolve()});
   return structuredClone(a);
 }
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
  await expect(claude).toContainText("Checking…");
  await expect(page.getByRole("button", { name: /Codex/ })).toContainText(
    "Needs attention",
  );
  await expect(button("Repair")).toBeEnabled();
  await expect(button("Repair all")).toBeDisabled();
  await page.evaluate(() => window.finish());
  const step = await page.evaluate(() => window.guideStep);
  await expect(page.locator(`[data-guide="${step.anchor}"]`)).toBeVisible();
  expect(step.body).toContain("Remove all integrations");
  await expect(claude).toContainText("Healthy");
  await expect(page.getByText("Custom agents")).toHaveCount(0);
  await expect(page.getByText("Custom plugins")).toHaveCount(0);
  await expect(button("Repair")).toHaveCount(1);
  await expect(button("Remove integration")).toHaveCount(0);
  // The inventory can miss an app whose integration files are still present.
  const missing = page.getByRole("button", { name: /WorkBuddy/ });
  await expect(missing).toContainText("Client not detected");
  await missing.click();
  await expect(page.getByText("Installed", { exact: true })).toBeVisible();
  await expect(button("Repair")).toHaveCount(1);
  await missing.click();
  await claude.click();
  await expect(claude).toHaveAttribute("aria-expanded", "true");
  await page.getByText("View contents").click();
  await expect(page.getByText("sample command")).toBeVisible();
  expect(
    await page.evaluate(() => window.pages[window.pages.indexOf("agents") + 1]),
  ).toBe("hooks-settings");
  await button("Remove integration").first().click();
  await button("Cancel").click();
  const check = ["inventory", "inspect", "inspect", "inspect"];
  expect(await page.evaluate(() => window.calls)).toEqual(check);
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
    ...check,
    "restore",
    ...check,
    "repair",
    ...check,
    "repair",
    ...check,
  ]);
});
