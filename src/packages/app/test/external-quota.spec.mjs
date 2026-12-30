import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  timezoneId: "UTC",
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

async function mount(page, fixture) {
  const entry = join(import.meta.dirname, "external-quota-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "ExternalQuotaFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "external-quota-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) => (id === entry ? fixture : null),
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
}

test("Claude source waits for a confirmed save and retires old readings", async ({
  page,
}) => {
  await mount(
    page,
    `
        import React from "react";
        import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
        import { createRoot } from "react-dom/client";
        import { provider, snapshotWith } from "@agent-hud/protocol/test-fixtures";
        import { translator } from "@agent-hud/ui/format";
        import { BrandQuota } from "../src/settings/brands/BrandQuota";
        import { quotaItems } from "../src/settings/agents/quota-rows";
        import { useHUD } from "../src/lib/use-hud";
        import { agentItems } from "../src/settings/brands/agent-items";
        const root = createRoot(document.body);
        const t = translator("en");
        const brand = {id:"claude",name:"Claude",here:true,engines:[],quota:["claude"]};
        const external = "external-file";
        let choice = "cli";
        const current = () => {
          const local = choice === external;
          const level = local ? "off" : "full";
          const source = provider("claude", {
            quotaReading:{level, choices:["off","official","full"]},
            accountStatus:{status:"ready", notice:local ? "Stale observation" : null,
              quotaSources:{choice,engineChoices:["smart","desktop","cli"], ways:[
                {id:"cli",name:"CLI"},{id:external,name:"External local quota file"}
              ]}}
          });
          const snapshot = snapshotWith({providers:[source],
            accounts:local ? [] : [{provider:"claude",id:"old",label:"Previous account"}],
            quotas:[{id:"window",vendor:"claude",name:"5h",usedPercent:87,
              status:local ? "stale" : "normal",readFrom:{id:choice}}]});
          snapshot.settings.quotaSource = {claude:choice};
          snapshot.settings.quotaReading = {claude:level};
          return snapshot;
        };
        window.fetch = async (url, options) => {
          const {method, params} = JSON.parse(options.body);
          if (method === "set_setting") {
            window.request = params;
            const saved = await new Promise(resolve => { window.complete = resolve; });
            if (!saved) return Response.json({error:{message:"Disk full"}}, {status:500});
            choice = params.value.claude;
          }
          return Response.json({result:current()});
        };
        function Settings() {
          const {snapshot,act} = useHUD();
          if (!snapshot) return null;
          const [row] = agentItems(t, snapshot, {}, [brand], null);
          return <TooltipProvider>
            <output>{row.dotLabel} {row.value}</output>
            <BrandQuota t={t} snapshot={snapshot} layout={{}}
              item={quotaItems(snapshot,{})[0]} action={act}/>
          </TooltipProvider>;
        }
        root.render(<Settings/>);
      `,
  );
  const source = page.getByRole("combobox", { name: "Source", exact: true });
  const reading = page.getByRole("combobox", { name: "Quota reading" });
  const choose = async () => {
    await source.click();
    await page
      .getByRole("option", { name: "External local quota file" })
      .click();
    await expect(source).toBeDisabled();
    await expect(page.getByText("Saving…")).toBeVisible();
    await expect(reading).toContainText("Everything");
  };
  await expect(page.locator("output")).toContainText("87%");
  await choose();
  expect(await page.evaluate(() => window.request)).toEqual({
    key: "quotaSource",
    provider: "claude",
    value: { claude: "external-file" },
  });
  await page.evaluate(() => window.complete(false));
  await expect(page.getByRole("alert")).toContainText("Disk full");
  await expect(reading).toContainText("Everything");
  await expect(page.getByText("Previous account")).toBeVisible();
  await choose();
  await page.evaluate(() => window.complete(true));
  await expect(source).toContainText("External local quota file");
  await expect(reading).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByText("Previous account")).toHaveCount(0);
  await expect(page.locator("output")).toHaveText("Could not be read");
  await expect(page.getByText("Stale observation")).toBeVisible();
});

test("history and plan answers stay with their source and account", async ({
  page,
}) => {
  await mount(
    page,
    `
    import React from "react";
    import { createRoot } from "react-dom/client";
    import { snapshotWith } from "@agent-hud/protocol/test-fixtures";
    import { PanelServicesProvider } from "@agent-hud/hud/PanelContext";
    import { quotaAccountScope } from "@agent-hud/hud/panel/quota-groups";
    import { QuotaHistorySection } from "@agent-hud/hud/panel/QuotaHistorySection";
    import { useOverview } from "../src/statistics/dashboard/use-overview";
    const root = createRoot(document.body);
    const end = Date.parse("2026-10-10T12:00:00Z");
    const span = { from:end - 86400000, to:end, bucketMinutes:60 };
    const pending = window.pending = [];
    const ask = (method) => method === "statistics" ? Promise.resolve({})
      : new Promise(resolve => pending.push({method, resolve}));
    const services = {query:ask};
    window.finish = (start, accountId, name) => {
      const row = {id:"5h", vendor:"claude", accountId, name, account:name+"@example.invalid"};
      const other = {id:"other", vendor:"claude", accountId:"other", name:"Other"};
      for (const {method, resolve} of pending.slice(start, start + 3))
        resolve(method === "quota_history" ? {windows:[row,other]} : {accounts:[{name}]});
    };
    function Dashboard({snapshot, panel}) {
      const {quota, plans} = useOverview({
        action:ask, revision:1, active:true, span, end, kinds:[], providers:null,
        models:null, timeZone:"UTC", quotaSpan:span, rangeKey:"today",
        quotaScope:quotaAccountScope(snapshot),
      });
      return <PanelServicesProvider value={services}>
        <output data-panel={panel}>{quota?.windows[0]?.name}/{plans?.accounts[0]?.name}</output>
        <QuotaHistorySection key={panel} snapshot={snapshot} light={true}/>
      </PanelServicesProvider>;
    }
    window.show = (accountId, id, panel = 0) => {
      const snapshot = snapshotWith({statisticsRevision:1, generatedAt:new Date(end).toISOString(),
        quotas:[{id:"5h", vendor:"claude", accountId, readFrom:{id}, usedPercent:10},
          {id:"other", vendor:"claude", accountId:"other", usedPercent:20}]});
      snapshot.settings.quotaSource = {claude:id};
      root.render(<Dashboard snapshot={snapshot} panel={panel}/>);
    };
    window.show("a","cli");
  `,
  );
  const ready = (count) =>
    expect.poll(() => page.evaluate(() => window.pending.length)).toBe(count);
  const hud = page.locator(".hud-source-quota-history");
  const stats = page.locator("output");
  await ready(3);
  await page.evaluate(() => window.finish(0, "a", "First"));
  await expect(hud).toContainText("First@example.invalid");
  await expect(stats).toHaveText("First/First");

  // Same clock, revision and window id. Change only the source, then
  // reopen the panel on a different account before the second answer.
  await page.evaluate(() => window.show("a", "external-file"));
  await ready(6);
  await expect(hud).not.toContainText("First");
  await expect(stats).toHaveText("/");
  await page.evaluate(() => window.show("b", "external-file", 1));
  await ready(9);
  await expect(hud).not.toContainText("First");
  await page.evaluate(() => window.finish(6, "b", "Current"));
  await expect(hud).toContainText("Current");
  await expect(stats).toHaveText("Current/Current");
  await page.evaluate(() => {
    window.finish(3, "a", "Late");
    window.show("b", "external-file", 2);
  });
  await expect(stats).toHaveAttribute("data-panel", "2");
  await expect(hud).toContainText("Current");
  await expect(stats).toHaveText("Current/Current");

  // Even the latest query can answer for an older Core projection.
  await page.evaluate(() => window.show("c", "external-file", 3));
  await ready(12);
  await page.evaluate(() => window.finish(9, "b", "Mismatched"));
  await expect(hud).toContainText("Other");
  await expect(hud).not.toContainText("Mismatched");
});
