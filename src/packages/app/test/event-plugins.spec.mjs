import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("event subscriptions need explicit content access and can be narrowed and revoked", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "event-plugins-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "PluginsFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "plugins-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
import React from "react";
import {createRoot} from "react-dom/client";
import {ExperimentalPane} from "../src/settings/ExperimentalPane";
import {CustomAgentReports} from "../src/settings/brands/CustomAgentReports";
import {SettingsNavigation} from "../src/settings/SettingsNavigation";

import {sidebarPages} from "../src/settings/pages";
window.pages=sidebarPages([],x=>x,"en").map(p=>p.id);
window.changes=[];
const row={name:"review",valid:true,revision:"v1",requiresContent:true,enabled:false,configured:false,events:["session.request.opened","session.request.closed"],selected:[],targets:["https://example.org"]};
let agents=[];
async function action(method,{change,pick}={}){
 if(method==="custom_agents"){
   if(pick)return pick==="executable"?"/bin/myagent":"/tmp/.agent";
   if(change?.format==="claude")window.registration=change;
   if(change) agents=change.remove?agents.filter(a=>a.id!==change.id):[...agents,{id:"custom-auto",...change,example:"echo session.created"}];
   return agents;
 }
 if(method!=="standard_plugins")throw Error(method);
 if(change){
   if(window.fail)throw Error("write failed");
   window.changes.push(change);
   row.enabled=change.enabled;
   row.configured=change.enabled;
   row.selected=change.events??[];
 }
 return window.empty?[]:[structuredClone(row)];
}
function Settings(){
  const [config,update]=React.useState({});
  const [page,go]=React.useState("experimental");
  const [reports,report]=React.useState({});
  window.showAgents=()=>go("agents");
  window.report=report;
  if(page==="agents")return <SettingsNavigation.Provider value={go}>
    <CustomAgentReports action={action} reports={reports}/>
  </SettingsNavigation.Provider>;
  return <ExperimentalPane section={page.split("/")[1]} snapshot={{connection:{platform:"macos"}}} action={action} active={false} config={config} update={patch=>update(old=>({...old,...patch}))}/>;
}
createRoot(document.body).render(<Settings/>);
`
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const button = (name) => page.getByRole("button", { name, exact: true });
  const toggle = (name) => page.getByRole("switch", { name, exact: true });
  expect(await page.evaluate(() => window.pages)).not.toContain(
    "event-plugins",
  );
  await expect(
    page.getByRole("heading", { name: "Custom agents" }),
  ).toBeVisible();
  const browser = toggle("Browser extension");
  await expect(browser).not.toBeChecked();
  await browser.click();
  await expect(browser).toBeChecked();
  await expect(toggle("Show after each copy")).not.toBeChecked();
  await browser.click();
  await expect(browser).not.toBeChecked();
  const name = page.getByLabel("Name", { exact: true });
  await expect(page.getByLabel("Agent ID")).toHaveCount(0);
  await name.fill("My Agent");
  await button("Choose file").click();
  await expect(button("Install hooks")).toBeDisabled();
  await button("Choose folder").click();
  await expect(page.getByText("/tmp/.agent/settings.json")).toBeVisible();
  await button("Install hooks").click();
  await expect(page.getByText("My Agent", { exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.registration)).toEqual({
    format: "claude",
    name: "My Agent",
    directory: "/tmp/.agent",
    executable: "/bin/myagent",
  });
  await button("Remove").click();
  await button("Cancel").click();
  await button("Remove").click();
  await button("Remove").click();
  await expect(page.getByText("My Agent", { exact: true })).toHaveCount(0);
  await button("Advanced · Manual setup").click();
  await name.fill("Demo");
  await page.getByLabel("Agent ID").fill("codex");
  await expect(button("Add")).toBeDisabled();
  await page.getByLabel("Agent ID").fill("custom-demo");
  await button("Add").click();
  const command = page.getByText("agent-hud hook custom-demo");
  await expect(command).toBeVisible();
  await page.getByText("Terminal example").click();
  await expect(page.getByText("echo session.created")).toBeVisible();
  await page.evaluate(() => window.showAgents());
  const registered = page.locator(".brand-row").filter({ hasText: "Demo" });
  await expect(registered).toContainText("No recent reports");
  await expect(registered.getByRole("switch")).toHaveCount(0);
  await page.evaluate(() => window.report({ "custom-demo": Date.now() }));
  await expect(registered).toContainText("Last report");
  await expect(registered.locator(".brand-dot")).toHaveClass(/is-green/);
  await button("Manage").click();
  await expect(command).toBeVisible();
  await button("Remove").click();
  await expect(command).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Custom plugins" }),
  ).toBeVisible();
  const example = button("Example · Log completed turns with Python 3");
  await expect(example).toHaveAttribute("aria-expanded", "false");
  await example.click();
  await expect(page.getByText(/"command": "\.\/record\.py"/)).toBeVisible();
  await expect(page.getByText(/event = json.load/)).toBeVisible();
  await expect(page.getByText("2 · session.turn.completed")).toBeVisible();
  await example.click();
  expect(await page.evaluate(() => window.changes)).toEqual([]);
  await button("Choose events").click();
  await expect(button("Enable")).toBeDisabled();
  await toggle("Allow content access").click();
  await button("None").click();
  await expect(button("Enable")).toBeDisabled();
  await toggle("session.request.closed").click();
  await button("Enable").click();
  await expect(button("Disable and revoke")).toBeVisible();
  await button("Choose events").click();
  await expect(toggle("session.request.opened")).not.toBeChecked();
  await button("All").click();
  await button("Cancel").click();
  await page.evaluate(() => (window.fail = true));
  await button("Disable and revoke").click();
  await expect(page.getByRole("alert")).toHaveText("write failed");
  await page.evaluate(() => (window.fail = false));
  await button("Disable and revoke").click();
  await expect(button("Disable and revoke")).toHaveCount(0);
  expect(await page.evaluate(() => window.changes)).toEqual([
    {
      name: "review",
      enabled: true,
      revision: "v1",
      content: true,
      events: ["session.request.closed"],
    },
    { name: "review", enabled: false },
  ]);
  await page.evaluate(() => (window.empty = true));
  await button("Refresh").click();
  await expect(page.getByText("No event plugins found")).toBeVisible();
  await expect(
    page.getByText("~/.agent-hud/plugins/", { exact: true }),
  ).toBeVisible();
  await example.click();
  await expect(
    page.getByText("tail ~/.agent-hud/plugins/turn-log/turns.log"),
  ).toBeVisible();
  await page.evaluate(() => window.showAgents());
  await expect(
    page.getByRole("heading", { name: "Custom agents" }),
  ).toHaveCount(0);
});
