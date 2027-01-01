import { test, expect } from "@playwright/test";
import { mount } from "./mount-brand.mjs";

test.use({
  viewport: { width: 1280, height: 820 },
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Grok follows DeepSeek, owns the renamed IDE and CLI, and leaves Bot independent", async ({
  page,
}) => {
  await mount(
    page,
    `
    import React from "react";
    import { createRoot } from "react-dom/client";
    import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
    import { translator } from "@agent-hud/ui/format";
    import { snapshotWith } from "@agent-hud/protocol/test-fixtures";
    import { AgentsPage } from "../src/settings/brands/AgentsPage";
    import { BrandFittings } from "../src/settings/brands/BrandFittings";
    const engine=(id,name,kind,source=id)=>({id,name,kind,source,here:true,install:null});
    const row=(id,name,engines)=>({id,name,engines,here:true,quota:[],abilities:[],switches:[],fittings:[]});
    const grok={...row("grok-cli","Grok",[
      engine("grok-build","Grok Build","ide","cursor"),
      engine("grok-cli","Grok CLI","cli"),
    ]),quota:["grok-cli","cursor"],engineChoices:["smart","ide","cli"]};
    const rows=[
      row("deepseek","DeepSeek",[engine("deepseek","DeepSeek","desktop")]),
      grok,
      row("grok-bot","Grok Bot",[engine("grok-bot","Grok Bot","desktop")]),
    ];
    const snapshot=snapshotWith({providers:[]});
    snapshot.clients=rows.flatMap(r=>r.engines.map(({id})=>({id,detected:true,enabled:true})));
    window.calls=[];
    const action=async(method,params)=>{
      if(method==="brand_rows")return structuredClone(rows);
      if(method==="set_agent_engine")grok.engineChoice=params.choice;
      window.calls.push([method,params]);
    };
    const check={rows:["cursor","grok-cli"].map(brand=>({
      brand,fitting:"hooks",state:"failed",note:"Test",fix:"install"
    }))};
    createRoot(document.body).render(<TooltipProvider>
      <AgentsPage snapshot={snapshot} open="cursor" layout={{}} action={action} onLayout={async()=>{}} />
      <BrandFittings row={grok} check={check} t={translator("en")} fix={async(...args)=>{window.calls.push(args);}} />
    </TooltipProvider>);
  `,
  );
  await expect(page.locator(".brand-page-header h2")).toHaveText("Grok");
  await expect(page.locator(".brand-row-name")).toHaveText([
    "DeepSeek",
    "Grok",
    "Grok Bot",
  ]);
  const detail = page.locator(".brand-page");
  await expect(detail).toContainText("Grok Build");
  await expect(detail).toContainText("Grok CLI");
  const cli = detail.getByRole("tab", { name: "Command line" });
  await cli.click();
  await expect(cli).toHaveAttribute("aria-selected", "true");
  await page.getByRole("switch", { name: "Enable Grok", exact: true }).click();
  for (const name of ["Grok Build", "Grok CLI"]) {
    await page
      .locator(".brand-fitting")
      .filter({ hasText: name })
      .getByRole("button")
      .click();
  }
  expect(await page.evaluate(() => window.calls)).toEqual([
    ["set_agent_engine", { brand: "grok-cli", choice: "cli" }],
    ["set_provider", { id: "grok-build", enabled: false }],
    ["set_provider", { id: "grok-cli", enabled: false }],
    ["set_provider", { id: "cursor", enabled: false }],
    ["cursor", "hooks", "install"],
    ["grok-cli", "hooks", "install"],
  ]);
  await page.locator(".brand-row-open").filter({ hasText: "Grok Bot" }).click();
  await expect(detail.locator("h2").first()).toHaveText("Grok Bot");
  await expect(detail).not.toContainText("Grok CLI");
});
