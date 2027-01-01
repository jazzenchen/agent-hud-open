import { test, expect } from "@playwright/test";
import { build } from "vite";
import { dirname, join } from "node:path";

test.use({
  offline: true,
  launchOptions: {
    executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
  },
});

async function mountPanelRaceFixture(page) {
  const entry = join(import.meta.dirname, "panel-race-fixture.jsx");
  const [bundle] = await build({
    configFile: false,
    root: dirname(import.meta.dirname),
    resolve: { dedupe: ["react", "react-dom"] },
    define: { "process.env.NODE_ENV": JSON.stringify("production") },
    logLevel: "error",
    build: {
      write: false,
      lib: { entry, name: "PanelRaceFixture", formats: ["iife"] },
    },
    plugins: [
      {
        name: "panel-race-fixture",
        resolveId: (id) => (id === entry ? id : null),
        load: (id) =>
          id === entry
            ? `
        import React from "react";
        import { flushSync } from "react-dom";
        import { createRoot } from "react-dom/client";
        import { PanelServicesProvider, usePanelQuery } from "../src/PanelContext";

        const root = createRoot(document.body);
        window.pending = [];
        function Reader({ label, revision }) {
          const result = usePanelQuery("sessions", { scope: "active" }, revision, true);
          return <div data-testid={label}>{result.error ?? result.data?.items[0].state ?? "none"}</div>;
        }
        // Each copy takes the services of its own snapshot, as MeasuringCopy does.
        window.draw = (copies) => flushSync(() => root.render(
          copies.map(([engineGeneration, revision], i) => {
            const services = {
              engineGeneration,
              query: () => new Promise((resolve, reject) => window.pending.push({ resolve, reject })),
            };
            return <PanelServicesProvider key={i} value={services}>
              <Reader label={i ? "measuring" : "visible"} revision={revision} />
            </PanelServicesProvider>;
          })
        ));
      `
            : null,
      },
    ],
  });

  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
}

// Each copy carries [engine generation, revision]. A fresh services object
// on every render exercises the real App's inline callbacks.
async function draw(page, expectedCalls, ...copies) {
  const count = await page.evaluate((copies) => {
    window.draw(copies);
    return window.pending.length;
  }, copies);
  expect(count).toBe(expectedCalls);
}
async function answer(page, call, state) {
  await page.evaluate(
    ([call, state]) => {
      window.pending[call - 1].resolve({ items: [{ state }] });
    },
    [call, state],
  );
}

test("a late answer cannot undo a newer state across panels, retries or remounts", async ({
  page,
}) => {
  await mountPanelRaceFixture(page);
  const visible = page.getByTestId("visible");
  const measuring = page.getByTestId("measuring");
  await draw(page, 1, [1, 1]);
  await draw(page, 1, [1, 1]);
  await draw(page, 2, [1, 2]);
  await answer(page, 2, "idle");
  await expect(visible).toHaveText("idle");
  await answer(page, 1, "running");
  await draw(page, 3, [1, 3], [1, 3]);
  await expect(measuring).toHaveText("idle");
  await expect(visible).toHaveText("idle");
  await page.evaluate(() =>
    window.pending[2].reject(new Error("Engine stopped")),
  );
  await expect(visible).toContainText("Engine stopped");
  await draw(page, 4, [1, 3], [1, 3]);
  await answer(page, 4, "waiting");
  await expect(visible).toHaveText("waiting");
  await expect(measuring).toHaveText("waiting");
  await draw(page, 4);
  await draw(page, 5, [2, 0]);
  await expect(visible).toHaveText("waiting");
  await answer(page, 5, "running");
  await expect(visible).toHaveText("running");
});

test("a deferred measurement crossing a restart shares each request exactly once", async ({
  page,
}) => {
  await mountPanelRaceFixture(page);
  await draw(page, 1, [1, 1], [1, 1]);
  await draw(page, 2, [1, 2], [1, 1]);
  await draw(page, 2, [1, 2], [1, 2]);
  await answer(page, 2, "idle");
  await expect(page.getByTestId("measuring")).toHaveText("idle");
  await draw(page, 3, [1, 3], [1, 2]);
  // The measuring copy finishes its old revision 3 as the live one restarts.
  await draw(page, 4, [2, 0], [1, 3]);
  await draw(page, 4, [2, 0], [2, 0]);
  await expect(page.getByTestId("visible")).toHaveText("idle");
  await answer(page, 4, "waiting");
  await expect(page.getByTestId("measuring")).toHaveText("waiting");
  await answer(page, 3, "running");
  // A restart at the very same revision still needs one fresh request.
  await draw(page, 5, [3, 0], [3, 0]);
  await expect(page.getByTestId("visible")).toHaveText("waiting");
  await answer(page, 5, "idle");
  await expect(page.getByTestId("visible")).toHaveText("idle");
  await expect(page.getByTestId("measuring")).toHaveText("idle");
});
