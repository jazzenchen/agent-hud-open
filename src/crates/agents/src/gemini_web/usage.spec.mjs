import { test, expect } from "@playwright/test";
import { readFileSync } from "node:fs";

const script = readFileSync(new URL("./usage.js", import.meta.url), "utf8");

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

test("Gemini usage checks the complete visible timestamp", async ({ page }) => {
  // Fulfill the document locally so the production origin check runs too.
  const url = "https://gemini.google.com/usage";
  await page.route(url, (route) =>
    route.fulfill({ contentType: "text/html", body: "<main></main>" }),
  );
  await page.goto(url);
  async function read(stamp, bare = false) {
    await page.setContent(`<main>
      ${bare ? stamp : `<div><time>${stamp}</time><button>Help</button></div>`}
      <section>
        <div><h3>当前用量</h3><span>已用 0%</span></div>
        <div><strong>每周限额</strong><span>已使用 20%</span></div>
      </section>
    </main>`);
    return page.evaluate(script);
  }
  expect(await read("1 小时 <span>2 分钟前更新</span>")).toBeNull();
  expect(await read("1 小时 <span>2 分钟前更新</span>", true)).toBeNull();
  expect(await read("１ 小时零 <span>2 分钟前更新</span>", true)).toBeNull();
  expect(
    await read(
      "<span>1</span><span>hour</span><span>Updated 2 minutes ago</span>",
      true,
    ),
  ).toBeNull();
  expect(
    await read("<span>1 小时</span><span>2 分钟前更新</span>", true),
  ).toBeNull();
  expect(await read("<span>1 小时</span><span>2 分钟前更新</span>")).toBeNull();
  expect(
    await read("<span>Last updated</span> 1 hour <b>2 minutes ago</b>"),
  ).toBeNull();
  expect(await read("<span>2</span> 分钟前<span>更新</span>")).toMatchObject({
    age: 2,
  });
  expect(await read("Last updated <b>62</b> minutes ago")).toMatchObject({
    age: 62,
  });
});
