import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  timezoneId: "UTC",
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test.beforeEach(async ({ page }) => {
  const entry = join(import.meta.dirname, "quota-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "QuotaFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "quota-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { TooltipProvider } from "@agent-hud/ui/components/tooltip";
        import { createRoot } from "react-dom/client";
        import { provider, snapshotWith } from "@agent-hud/protocol/test-fixtures";
        import { translator } from "@agent-hud/ui/format";
        import { BrandQuota } from "../src/settings/brands/BrandQuota";
        import { vendorsFromSnapshot } from "@agent-hud/hud/model";
        import { agentItems, switchIds } from "../src/settings/brands/agent-items";
        import { quotaItems } from "../src/settings/agents/quota-rows";
        const root = createRoot(document.body);
        const id = "antigravity";
        const action = async (method, params) => {
          if (method === "refresh") {
            window.request = params;
            if (window.rejectRefresh) throw new Error("Bridge unavailable");
            window.show({busy:true});
          }
        };
        window.show = ({busy, empty, transientNotice, notice} = {}) => {
          const source = provider(id, {accountStatus: {
            checkedAt:"2026-11-04T10:10:00Z", transientNotice, notice,
            status:notice ? "error" : empty ? "unavailable" : "ready",
            quotaSources:{ways:[],engineChoices:[],choice:"auto"},
          }});
          const snapshot = snapshotWith({providers:[source],accountsAsking: busy ? [id] : [],
            quotas:empty ? [] : [{vendor:id, id:"w", name:"Gemini", usedPercent:7,
              accountId:"example", observedAt:"2026-11-04T10:03:04Z"}]});
          window.item = here => agentItems(translator("en"), snapshot, {}, [
            {id, name:id, quota:[id], engines:[{id}], here},
          ], null)[0];
          root.render(<TooltipProvider><BrandQuota t={translator("en")} snapshot={snapshot} layout={{}}
            item={quotaItems(snapshot,{})[0]} action={action}/></TooltipProvider>);
        };
        window.plan = (id, enabled) => {
          const row = {id, name:id, quota:[id], engines:[], here:false};
          const snapshot = snapshotWith({providers:[provider(id, {enabled, detected:enabled, quotaOnly:true})]});
          return {
            targets: switchIds(row),
            item: agentItems(translator("en"), snapshot, {}, [row], null)[0],
            hud: vendorsFromSnapshot(snapshot, "simple").map(v => v.key),
          };
        };
        window.show();
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
});

test("standalone plans have independent switches before a reading and after disabling", async ({
  page,
}) => {
  for (const id of ["glm", "minimax"]) {
    expect(
      await page.evaluate((id) => window.plan(id, true), id),
    ).toMatchObject({
      targets: [id],
      item: { on: true, absent: false, dotLabel: "Nothing read yet" },
      hud: [],
    });
    expect(
      await page.evaluate((id) => window.plan(id, false), id),
    ).toMatchObject({
      targets: [id],
      item: { on: false, absent: false, dotLabel: "Off" },
      hud: [],
    });
  }
});

test("agent refresh keeps the sampled time and shows errors beside cached windows", async ({
  page,
}) => {
  // A reading keeps the row visible without claiming a local app is installed.
  expect(await page.evaluate(() => window.item(false))).toMatchObject({
    dotLabel: "Quota only",
    absent: false,
  });
  expect(await page.evaluate(() => window.item(true))).toMatchObject({
    dotLabel: "Ready",
    absent: false,
    on: true,
  });
  const refresh = page.getByRole("button", { name: "Refresh", exact: true });
  const row = page
    .locator(".settings-row")
    .filter({ hasText: "Last refreshed" });
  await expect(row).toContainText("10:03:04");
  await refresh.click();
  expect(await page.evaluate(() => window.request)).toEqual({
    provider: "antigravity",
  });
  await expect(
    page.getByRole("button", { name: "Refreshing…" }),
  ).toBeDisabled();
  await page.evaluate(() => window.show({ transientNotice: "No service" }));
  await expect(row).toContainText("No service");
  await expect(row).toContainText("10:03:04");
  await page.evaluate(() => window.show({ notice: "Sign in again" }));
  await expect(row).toContainText("Sign in again");
  await page.evaluate(() => window.show({ empty: true }));
  expect(await page.evaluate(() => window.item(false))).toMatchObject({
    dotLabel: "Not installed",
    absent: true,
  });
  await expect(row).toContainText("No quota or balance read yet");
  await page.evaluate(() => (window.rejectRefresh = true));
  await refresh.click();
  await expect(row).toContainText("Bridge unavailable");
  await page.evaluate(() => {
    window.rejectRefresh = false;
  });
  await refresh.click();
  await expect(
    page.getByRole("button", { name: "Refreshing…" }),
  ).toBeDisabled();
  await page.evaluate(() => window.show());
  await expect(row).toContainText("10:03:04");
  await expect(row.getByRole("status")).toHaveCount(0);
});
