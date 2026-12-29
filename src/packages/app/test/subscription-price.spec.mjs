import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("editing and resetting a subscription keeps the other account’s price", async ({
  page,
}) => {
  const entry = join(import.meta.dirname, "subscription-price-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "PriceFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "subscription-price-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { PricesPane } from "../src/settings/PricesPane";
        const root = createRoot(document.body);
        let prices = {"codex:two":{currency:"USD",monthly:75}};
        const show = () => root.render(<PricesPane
          action={action}
          snapshot={{settings:{customPlanPrices:prices}}}
        />);
        window.saved=[];
        async function action(name, params) {
          if (name === "set_setting" && params.key === "customPlanPrices") {
            prices = params.value;
            window.saved.push(prices);
            show();
            return;
          }
          if (name !== "price_list") throw Error("Unexpected " + name);
          const plans = ["one", "two"].map((name) => {
            const id = "codex:" + name;
            const custom = prices[id];
            const monthlyPrice = custom
              ? {currency:custom.currency,amount:custom.monthly,origin:"custom"}
              : {currency:"USD",amount:20,origin:"catalog"};
            return {id,provider:"codex",providerName:"Codex",name,
              planLabel:"Plus",free:monthlyPrice.amount === 0,
              monthlyPrice,custom};
          });
          return {kind:"prices",plans,models:[],localHosts:[],relays:[]};
        }
        show();
      `
            : null,
      },
    ],
  });
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
  const button = (name) => page.getByRole("button", { name, exact: true });
  const price = page.getByLabel("Monthly price", { exact: true });
  await expect(page.getByText("one · $20/mo")).toBeVisible();
  await button("Set price").click();
  await expect(price).toHaveValue("20");
  await price.fill("-1");
  await expect(button("Save")).toBeDisabled();
  await price.fill("100001");
  await expect(button("Save")).toBeDisabled();
  await page.getByRole("tab", { name: "CNY" }).click();
  await price.fill("148");
  await button("Save").click();
  await expect(page.getByText("one · ¥148/mo")).toBeVisible();
  await button("Edit price").first().click();
  await expect(price).toHaveValue("148");
  await price.fill("0");
  await button("Save").click();
  await expect(page.getByText("one · Free")).toBeVisible();
  await button("Edit price").first().click();
  await button("Use the automatic price").click();
  await expect(page.getByText("one · $20/mo")).toBeVisible();
  await expect(page.getByText("two · $75/mo")).toBeVisible();
  const other = { "codex:two": { currency: "USD", monthly: 75 } };
  expect(await page.evaluate(() => window.saved)).toEqual([
    { ...other, "codex:one": { currency: "CNY", monthly: 148 } },
    { ...other, "codex:one": { currency: "CNY", monthly: 0 } },
    other,
  ]);
});
