import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const script = readFileSync(new URL("./usage.js", import.meta.url), "utf8");
function run({
  week = 0,
  english = false,
  extra = 100,
  domain = "https://muse.ai",
  path = "/",
  mismatch = false,
  login = false,
  duplicate = false,
  extraOnly = false,
} = {}) {
  const common = {
    checkVisibility: () => true,
    getClientRects: () => [1],
    closest: () => null,
    getAttribute: () => null,
    children: [],
  };
  const bar = (s, x) => ({
    ...common,
    getAttribute: (t) =>
      ({ "aria-label": s, "aria-valuenow": String(x) })[t] ?? null,
  });
  const bars = [
    bar(english ? "Free plan" : "免费版", week),
    bar(english ? "Extra" : "额外用量", extra),
  ];
  if (extraOnly) bars.shift();
  const dialog = {
    ...common,
    contains: () => true,
    querySelector: (s) => (s.includes("progressbar") ? bars[0] : null),
    querySelectorAll: (s) => (s.includes("progressbar") ? bars : [heading]),
    innerText: english
      ? `Usage Free plan Weekly limit resets Jan 1, 20:00 ${week}% used Extra ${extra}% used 2.50 M tokens left`
      : "使用情况 免费版 周限额重置时间：1月1日 20:00 已使用 " +
        (mismatch ? 80 : week) +
        "% 额外使用额度 从不过期 已使用 " +
        extra +
        "% 剩余 1.20 亿个词元",
  };
  const heading = {
    ...common,
    parentElement: dialog,
    innerText: english ? "Usage" : "使用情况",
  };
  const window = {};
  window.top = window;
  return vm.runInNewContext(script, {
    window,
    document: {
      readyState: "complete",
      querySelector: () => login,
      querySelectorAll: () => (duplicate ? [dialog, dialog] : [dialog]),
    },
    location: { origin: domain, pathname: path },
  });
}
test("Muse reads the two labelled windows and preserves coarse precision", () => {
  assert.equal(run().week, 0);
  assert.equal(run().extra, 100);
  const r = run({ week: 99.5, extra: 2.5 });
  assert.equal(r.amount, "1.20");
  assert.equal(r.unit, "亿");
  assert.equal(r.extra, 2.5);
  assert.deepEqual(Object.keys(r).sort(), [
    "amount",
    "extra",
    "unit",
    "week",
    "weekReset",
  ]);
});
test("Muse rejects a foreign page and a chat", () => {
  for (const fixture of [
    { domain: "https://example.invalid" },
    { path: "/conversation" },
  ])
    assert.equal(run(fixture), null);
});

test("Muse reports terminal states without returning stale percentages", () => {
  for (const [fixture, phase] of [
    [{ login: true }, "signed-out"],
    [{ duplicate: true }, "ambiguous"],
    [{ week: 120 }, "percent"],
    [{ mismatch: true }, "percent"],
  ]) {
    const result = run(fixture);
    assert.equal(result.phase, phase);
    assert.deepEqual(Object.keys(result), ["phase"]);
  }
});
test("An extra bar alone cannot stand in for the weekly limit", () => {
  assert.equal(run({ week: 25, extra: 25, extraOnly: true }), null);
});
test("English coarse units do not invent a reset timestamp", () => {
  const r = run({ english: true });
  assert.equal(r.amount, "2.50");
  assert.equal(r.unit, "M");
  assert.equal(r.weekReset, undefined);
});
