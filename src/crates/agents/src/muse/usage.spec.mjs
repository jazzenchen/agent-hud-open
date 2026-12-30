import { test, expect } from "@playwright/test";
import { readFileSync } from "node:fs";

test.use({offline:true,launchOptions:{executablePath:process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH}});
const reader=readFileSync(new URL("./usage.js",import.meta.url),"utf8");
test("A usage pass waits for Settings and General and leaves main content alone",async({page})=>{
 const site="https://muse.ai/";
 await page.route(site,r=>r.fulfill({contentType:"text/html",body:`
  <main><button onclick="window.unwanted=true">Settings</button></main>
  <aside>
   <button aria-haspopup="menu" aria-expanded="false" onpointerdown="this.setAttribute('aria-expanded','true');menu.hidden=false">Settings</button>
   <div id="menu" role="menu" hidden>
    <button role="menuitem" onclick="menu.hidden=true; dialog.hidden=false">Settings</button>
   </div>
  </aside>
  <div role="dialog" id="dialog" hidden>
   <button role="tab" aria-selected="false" onclick="this.setAttribute('aria-selected','true');usage.hidden=false">General</button>
   <section id="usage" hidden>
    <h2>Usage</h2>
    <p>Weekly limit</p>
    <div role="progressbar" aria-label="Pro" aria-valuenow="43">43% used</div>
   </section>
  </div>`}));
 await page.goto(site);
 const run=()=>page.evaluate(reader);
 expect(await run()).toBeNull();
 await expect(page.getByRole("menuitem")).toBeVisible();
 expect(await run()).toBeNull();
 await expect(page.getByRole("dialog")).toBeVisible();
 expect(await run()).toBeNull();
 await expect(page.getByRole("progressbar")).toBeVisible();
 expect(await run()).toEqual({phase:"percent"});
 await page.locator("#usage p").evaluate(el => {el.textContent="Weekly limit resets tomorrow";});
 expect(await run()).toMatchObject({week:43});
 expect(await run()).toMatchObject({week:43});
 expect(await page.evaluate(()=>window.unwanted)).toBeUndefined();
 await page.setContent('<input type="password"/><aside><h2>Usage</h2><span>Weekly limit</span><div aria-label="Pro" aria-valuenow="43" role="progressbar">43% used</div></aside>');
 expect(await run()).toEqual({phase:"signed-out"});
});
