import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("the active Agents page exposes owner-controlled coordinator grants", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "coordinator-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "CoordinatorFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "coordinator-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import {createRoot} from "react-dom/client";
        import {Toaster} from "sonner";
        import {TooltipProvider} from "@agent-hud/ui/components/tooltip";
        import {AgentsPage} from "../src/settings/brands/AgentsPage";
        window.calls=[];
        const sessions=[
          {id:"test",source:"claude",title:"Sample session"},
          {id:"archived",source:"codex",title:"Archived session",archived:true},
          {id:"child",source:"claude",title:"Child session",parentId:"test"}
        ];
        function Fixture(){
          const [settings,setSettings]=React.useState({agentMessages:false});
          const [mode,setMode]=React.useState("live");
          window.demo=()=>setMode("demo");
          const action=React.useCallback(async(method,params)=>{
            if(method==="brand_rows"||method==="custom_agents")return [];
            window.calls.push({method,params});
            if(method==="set_setting"){
              setSettings(old=>({...old,[params.key]:params.value}));
            }
            if(method==="coordinator_owner"&&params.action==="issue"){
              return {token:"fixture-only-token"};
            }
            if(method==="coordinator_owner"&&params.action==="revoke"){
              return {revoked:true,withdrawal:{withdrawn:2,mayStillRun:1}};
            }
          },[]);
          return <TooltipProvider><Toaster/><AgentsPage snapshot={{mode,settings,sessions,clients:[],sources:[]}} action={action} layout={{}} onLayout={async()=>{}}/></TooltipProvider>;
        }
        createRoot(document.body).render(<Fixture/>);
        `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const enable = page.getByRole("switch", { name: "Enable agent messaging" });
  const grant = page.getByRole("button", { name: "Grant selected sessions" });
  await expect(
    page.getByText("External coordinator (experimental)"),
  ).toBeVisible();
  await expect(enable).not.toBeChecked();
  await expect(grant).toBeDisabled();
  await expect(page.getByText("Archived session")).toHaveCount(0);
  await expect(page.getByText("Child session")).toHaveCount(0);
  await page.getByRole("textbox", { name: "Coordinator name" }).fill("Nasa");
  await page.getByRole("checkbox", { name: "claude: Sample session" }).check();
  await expect(grant).toBeDisabled();
  expect(await page.evaluate(() => window.calls)).toEqual([]);
  await enable.click();
  await expect(grant).toBeEnabled();
  await grant.click();
  await expect(page.getByLabel("Coordinator grant token")).toHaveAttribute(
    "type",
    "password",
  );
  await expect(page.getByRole("button", { name: "Copy token" })).toBeVisible();
  await page.getByRole("button", { name: "Revoke" }).click();
  await expect(page.getByLabel("Coordinator grant token")).toHaveCount(0);
  await expect(
    page.getByText("2 pending withdrawals confirmed; 1 may still run.", {
      exact: false,
    }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.calls)).toEqual([
    { method: "set_setting", params: { key: "agentMessages", value: true } },
    {
      method: "coordinator_owner",
      params: {
        action: "issue",
        name: "Nasa",
        targets: [{ source: "claude", id: "test" }],
      },
    },
    { method: "coordinator_owner", params: { action: "revoke" } },
  ]);
  await page.evaluate(() => window.demo());
  await expect(
    page.getByText("External coordinator (experimental)"),
  ).toHaveCount(0);
});
