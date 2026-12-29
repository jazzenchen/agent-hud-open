import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

test.use({
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

const root = join(import.meta.dirname, "..");

test("Windows caption and guide overlays stay fixed inside Settings and Statistics windows", async ({
  page,
}) => {
  await page.setViewportSize({ width: 960, height: 680 });
  const [captionCss, guideCss, globalCss, settingsCss] = await Promise.all([
    readFile(join(root, "src/window-caption/window-caption.css"), "utf8"),
    readFile(join(root, "src/guide/guide.css"), "utf8"),
    readFile(join(root, "../ui/src/global.css"), "utf8"),
    readFile(join(root, "src/settings/settings.css"), "utf8"),
  ]);

  await page.setContent(`<!doctype html>
    <div class="apple-app">
      <div class="window-caption" data-active="true">
        <button type="button">-</button>
        <button type="button">[]</button>
        <button type="button" class="window-caption-close">x</button>
      </div>
      <aside class="apple-sidebar">Sidebar</aside>
      <main class="apple-content">Content</main>
      <div class="guide-scrim"></div>
      <div class="guide-spotlight"></div>
      <div class="guide-card" style="left: 240px; top: 120px; width: 320px;">Guide</div>
    </div>`);

  // Load overlay sheets before settings.css to match the bundle cascade order
  // where a `.apple-app > *` rule would otherwise win over fixed overlays.
  for (const content of [captionCss, guideCss, globalCss, settingsCss]) {
    await page.addStyleTag({ content });
  }

  const settingsMetrics = await page.evaluate(() => {
    const caption = document.querySelector(".window-caption");
    const sidebar = document.querySelector(".apple-sidebar");
    const content = document.querySelector(".apple-content");
    const card = document.querySelector(".guide-card");
    const scrim = document.querySelector(".guide-scrim");
    const spotlight = document.querySelector(".guide-spotlight");
    return {
      captionPos: getComputedStyle(caption).position,
      captionZ: getComputedStyle(caption).zIndex,
      captionRect: caption.getBoundingClientRect().toJSON(),
      sidebarRect: sidebar.getBoundingClientRect().toJSON(),
      contentRect: content.getBoundingClientRect().toJSON(),
      cardPos: getComputedStyle(card).position,
      scrimPos: getComputedStyle(scrim).position,
      spotlightPos: getComputedStyle(spotlight).position,
    };
  });

  expect(settingsMetrics.captionPos).toBe("fixed");
  expect(settingsMetrics.captionZ).toBe("1000");
  expect(settingsMetrics.captionRect.top).toBe(0);
  expect(settingsMetrics.captionRect.right).toBe(960);
  expect(settingsMetrics.sidebarRect.left).toBe(0);
  expect(settingsMetrics.sidebarRect.width).toBe(212);
  expect(settingsMetrics.contentRect.left).toBe(212);
  expect(settingsMetrics.contentRect.width).toBe(960 - 212);
  expect(settingsMetrics.cardPos).toBe("fixed");
  expect(settingsMetrics.scrimPos).toBe("fixed");
  expect(settingsMetrics.spotlightPos).toBe("fixed");

  await page.setContent(`<!doctype html>
    <html data-see-through="glass"><body>
    <div class="statistics-window">
      <header class="statistics-toolbar">
        <span class="statistics-toolbar-spacer"></span>
        <div>Tabs</div>
        <div>
          <div class="window-caption" data-active="true">
            <button type="button">-</button>
            <button type="button">[]</button>
            <button type="button" class="window-caption-close">x</button>
          </div>
        </div>
      </header>
      <div class="statistics-scroll">Usage</div>
    </div></body></html>`);
  for (const content of [captionCss, globalCss]) {
    await page.addStyleTag({ content });
  }

  const statsMetrics = await page.evaluate(() => {
    const win = document.querySelector(".statistics-window");
    const toolbar = document.querySelector(".statistics-toolbar");
    const caption = document.querySelector(".window-caption");
    return {
      toolbarZ: getComputedStyle(toolbar).zIndex,
      captionPos: getComputedStyle(caption).position,
      captionRect: caption.getBoundingClientRect().toJSON(),
      afterContent: getComputedStyle(win, "::after").content,
    };
  });

  expect(statsMetrics.toolbarZ).toBe("20");
  expect(statsMetrics.captionPos).toBe("fixed");
  expect(statsMetrics.captionRect.right).toBe(960);
  expect(statsMetrics.afterContent).toBe("none");
});

test("Windows caption clearance, font fallbacks, and overlay scrollbar hit-testing", async ({
  page,
}) => {
  await page.setViewportSize({ width: 960, height: 680 });
  const [captionCss, globalCss, settingsCss] = await Promise.all([
    readFile(join(root, "src/window-caption/window-caption.css"), "utf8"),
    readFile(join(root, "../ui/src/global.css"), "utf8"),
    readFile(join(root, "src/settings/settings.css"), "utf8"),
  ]);

  await page.setContent(`<!doctype html>
    <div class="apple-app overlay-scrollbars" data-own-caption="true">
      <div class="window-caption" data-active="true">
        <button type="button">-</button>
        <button type="button">[]</button>
        <button type="button" class="window-caption-close">x</button>
      </div>
      <aside class="apple-sidebar">
        <div class="sidebar-drag-space"></div>
      </aside>
      <main class="apple-content">
        <div class="settings-header"><h1>General</h1></div>
      </main>
    </div>
    <div class="overlay-scrollbar-thumb" id="hidden-thumb"></div>
    <div class="overlay-scrollbar-thumb" id="shown-thumb" data-visible=""></div>`);

  for (const content of [captionCss, globalCss, settingsCss]) {
    await page.addStyleTag({ content });
  }

  const metrics = await page.evaluate(() => {
    const rootStyle = getComputedStyle(document.documentElement);
    const dragSpace = document.querySelector(".sidebar-drag-space");
    const header = document.querySelector(".settings-header");
    const hiddenThumb = document.getElementById("hidden-thumb");
    const shownThumb = document.getElementById("shown-thumb");
    return {
      fontSans: rootStyle.getPropertyValue("--font-sans"),
      fontMono: rootStyle.getPropertyValue("--font-mono"),
      dragSpaceHeight: dragSpace.getBoundingClientRect().height,
      headerPaddingTop: parseFloat(getComputedStyle(header).paddingTop),
      hiddenThumbPointerEvents: getComputedStyle(hiddenThumb).pointerEvents,
      shownThumbPointerEvents: getComputedStyle(shownThumb).pointerEvents,
    };
  });

  expect(metrics.fontSans).toContain("Segoe UI Variable");
  expect(metrics.fontSans).toContain("Microsoft YaHei UI");
  expect(metrics.fontMono).toContain("Cascadia Mono");
  expect(metrics.fontMono).toContain("Consolas");
  expect(metrics.dragSpaceHeight).toBe(14);
  expect(metrics.headerPaddingTop).toBeGreaterThanOrEqual(34);
  expect(metrics.hiddenThumbPointerEvents).toBe("none");
  expect(metrics.shownThumbPointerEvents).toBe("auto");
});
