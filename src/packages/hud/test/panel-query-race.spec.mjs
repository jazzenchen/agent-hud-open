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
        import { createRoot } from "react-dom/client";
        import { PanelServicesProvider, usePanelQuery } from "../src/PanelContext";

        window.pending = new Map();
        window.calls = [];
        const queryImpl = (method, params) => {
          const id = window.calls.length + 1;
          window.calls.push({ id, method, params });
          return new Promise((resolve, reject) => {
            window.pending.set(id, { resolve, reject });
          });
        };

        function Reader({ label, revision }) {
          const result = usePanelQuery("sessions", { scope: "active" }, revision, true);
          const state = result.error
            ? "err:" + result.error
            : (result.data?.sessions?.[0]?.state ?? "none");
          return <div data-testid={label}>{state}</div>;
        }

        function Fixture() {
          const [revision, setRevision] = React.useState(1);
          const [lagRevision, setLagRevision] = React.useState(null);
          const [tick, setTick] = React.useState(0);
          const [showPrimary, setShowPrimary] = React.useState(true);
          const [showSecond, setShowSecond] = React.useState(false);
          window.setRevision = setRevision;
          window.setLagRevision = setLagRevision;
          window.rerenderInlineServices = () => setTick((n) => n + 1);
          window.setShowPrimary = setShowPrimary;
          window.setShowSecond = setShowSecond;
          // Mirrors App.tsx creating an inline panelServices object literal every render.
          const services = { query: (m, p) => queryImpl(m, p), tick };
          return (
            <PanelServicesProvider value={services}>
              {showPrimary ? <Reader label="primary" revision={revision} /> : null}
              {showSecond ? (
                <Reader
                  label="secondary"
                  revision={lagRevision ?? revision}
                />
              ) : null}
            </PanelServicesProvider>
          );
        }
        createRoot(document.body).render(<Fixture />);
      `
            : null,
      },
    ],
  });

  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: bundle.output[0].code });
}

test("out-of-order older revision, cross-panel remount, failure recovery, and Core epoch reset behave deterministically", async ({
  page,
}) => {
  await mountPanelRaceFixture(page);

  await expect(page.getByTestId("primary")).toHaveText("none");
  expect(await page.evaluate(() => window.calls.length)).toBe(1);

  // 1. Normal parent re-renders with new inline services object literal do not duplicate cached RPCs.
  await page.evaluate(() => {
    window.rerenderInlineServices();
    window.rerenderInlineServices();
  });
  expect(await page.evaluate(() => window.calls.length)).toBe(1);

  // 2. Out-of-order resolution: rev 2 resolves ("idle") before slow rev 1 ("running").
  await page.evaluate(() => window.setRevision(2));
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(2);
  await page.evaluate(() => {
    window.pending.get(2).resolve({
      sessions: [{ id: "s1", state: "idle" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("idle");

  await page.evaluate(() => {
    window.pending.get(1).resolve({
      sessions: [{ id: "s1", state: "running" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("idle");

  // 3. Cross-panel remount + advancing to rev 3 keeps rev 2's settled "idle" answer until rev 3 finishes.
  await page.evaluate(() => {
    window.setShowSecond(true);
    window.setRevision(3);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(3);
  await expect(page.getByTestId("secondary")).toHaveText("idle");
  await expect(page.getByTestId("primary")).toHaveText("idle");

  // 4. Failure + recovery: rev 3 fails -> error shown on rev 3 & evicted from cache;
  // normal re-render retries rev 3 without losing rev 2's retained latest fallback on rev 4, and succeeds!
  await page.evaluate(() => {
    window.pending.get(3).reject(new Error("Engine stopped"));
  });
  await expect(page.getByTestId("primary")).toContainText("err:");

  // Normal parent re-render with inline services retries failed rev 3 because cache evicted it!
  await page.evaluate(() => window.rerenderInlineServices());
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(4);
  await page.evaluate(() => {
    window.pending.get(4).resolve({
      sessions: [{ id: "s1", state: "waiting" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("waiting");
  await expect(page.getByTestId("secondary")).toHaveText("waiting");

  // 5. Core respawn / epoch reset (revision drops 3 -> 0, including after full unmount & remount):
  // keeps showing "waiting" while epoch 1 rev 0 loads, misses old epoch cache, then updates to "running-epoch1"!
  await page.evaluate(() => {
    window.setShowPrimary(false);
    window.setShowSecond(false);
  });
  await page.evaluate(() => {
    window.setRevision(0);
    window.setShowPrimary(true);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(5);
  await expect(page.getByTestId("primary")).toHaveText("waiting");

  await page.evaluate(() => {
    window.pending.get(5).resolve({
      sessions: [{ id: "s1", state: "running-epoch1" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("running-epoch1");
});

test("two simultaneously mounted readers share one request per revision, tolerate deferred MeasuringCopy lag, and do not double-bump epoch on Engine restart", async ({
  page,
}) => {
  await mountPanelRaceFixture(page);

  // Keep both primary (VisiblePanel) and secondary (MeasuringCopy) mounted continuously.
  await page.evaluate(() => {
    window.setShowSecond(true);
  });
  expect(await page.evaluate(() => window.calls.length)).toBe(1);

  await page.evaluate(() => {
    window.pending.get(1).resolve({
      sessions: [{ id: "s1", state: "rev1-ok" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("rev1-ok");
  await expect(page.getByTestId("secondary")).toHaveText("rev1-ok");

  // Simulate normal revision advance where secondary (MeasuringCopy) lags at rev 1
  // while primary moves to rev 2, then secondary catches up to rev 2: only ONE new request.
  await page.evaluate(() => {
    window.setLagRevision(1);
    window.setRevision(2);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(2);
  await page.evaluate(() => {
    window.setLagRevision(null);
  });
  expect(await page.evaluate(() => window.calls.length)).toBe(2);

  await page.evaluate(() => {
    window.pending.get(2).resolve({
      sessions: [{ id: "s1", state: "rev2-ok" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("rev2-ok");
  await expect(page.getByTestId("secondary")).toHaveText("rev2-ok");

  // Advance both mounted readers together to rev 3: still only ONE new request (call #3).
  await page.evaluate(() => {
    window.setRevision(3);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(3);
  await page.evaluate(() => {
    window.pending.get(3).resolve({
      sessions: [{ id: "s1", state: "rev3-ok" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("rev3-ok");
  await expect(page.getByTestId("secondary")).toHaveText("rev3-ok");

  // Engine restarts while BOTH readers stay mounted: revision drops 3 -> 0.
  // Must issue ONLY ONE request (call #4, single epoch bump) and share its result across both readers!
  await page.evaluate(() => {
    window.setRevision(0);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(4);
  expect(await page.evaluate(() => window.calls.length)).toBe(4);
  // Both readers keep showing the previous epoch's last settled value until call #4 resolves.
  await expect(page.getByTestId("primary")).toHaveText("rev3-ok");
  await expect(page.getByTestId("secondary")).toHaveText("rev3-ok");

  await page.evaluate(() => {
    window.pending.get(4).resolve({
      sessions: [{ id: "s1", state: "respawn-rev0-shared" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("respawn-rev0-shared");
  await expect(page.getByTestId("secondary")).toHaveText("respawn-rev0-shared");
  expect(await page.evaluate(() => window.calls.length)).toBe(4);

  // Advance to rev 2 in epoch 1, then simulate Engine restart (2 -> 0) where secondary
  // (MeasuringCopy) lags at frozen rev 2 for one deferred commit before catching up to 0:
  // still only ONE request for rev 2 (call #5) and ONE request for respawn rev 0 (call #6)!
  await page.evaluate(() => {
    window.setRevision(2);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(5);
  await page.evaluate(() => {
    window.pending.get(5).resolve({
      sessions: [{ id: "s1", state: "epoch1-rev2" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("epoch1-rev2");
  await expect(page.getByTestId("secondary")).toHaveText("epoch1-rev2");

  await page.evaluate(() => {
    window.setLagRevision(2);
    window.setRevision(0);
  });
  await expect.poll(() => page.evaluate(() => window.calls.length)).toBe(6);
  await page.evaluate(() => {
    window.setLagRevision(null);
  });
  expect(await page.evaluate(() => window.calls.length)).toBe(6);
  await page.evaluate(() => {
    window.pending.get(6).resolve({
      sessions: [{ id: "s1", state: "epoch2-rev0-after-lag" }],
    });
  });
  await expect(page.getByTestId("primary")).toHaveText("epoch2-rev0-after-lag");
  await expect(page.getByTestId("secondary")).toHaveText(
    "epoch2-rev0-after-lag",
  );
  expect(await page.evaluate(() => window.calls.length)).toBe(6);
});
