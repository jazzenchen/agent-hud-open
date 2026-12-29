import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const script = readFileSync(new URL("./usage.js", import.meta.url), "utf8");
function run({
  cn = false,
  cur = "0% used",
  week = "100% used",
  age = "Updated 6 min ago",
  path = "/usage",
  domain = "https://gemini.google.com",
  hidden = false,
  duplicate = false,
  login = false,
  nested = false,
} = {}) {
  const common = {
    nodeType: 1,
    childElementCount: 0,
    closest: () => null,
    getClientRects: () => [1],
    querySelector: () => null,
  };
  function timestamp(text, children = []) {
    return {
      ...common,
      childElementCount: children.length,
      innerText: text,
      contains: (el) =>
        children.some((child) => child === el || child.contains(el)),
      children,
    };
  }
  const parts = nested
    ? age
        .split(/(?<!\d)(?=\d+\s*(?:hours|minutes|分钟|小时))/)
        .map((t) => timestamp(t))
    : [];
  const stamp = timestamp(age, parts);
  const wrapper = timestamp(age + " Help", [stamp, timestamp("Help")]);
  const group = {
    ...common,
    contains: () => true,
    childNodes: nested ? [...parts, wrapper.children[1]] : [wrapper],
  };
  const make = (title, content) => ({
    ...common,
    textContent: title,
    parentElement: {
      ...common,
      innerText: content,
      contains: () => false,
      parentElement: group,
    },
  });
  const a = make(cn ? "当前使用量" : "Current usage", cur),
    b = make(cn ? "每周限额" : "Weekly limit", week);
  if (hidden) b.closest = () => true;
  const win = {};
  win.top = win;
  class Today extends Date {
    constructor(...args) {
      if (!args.length) super(2026, 11, 31, 23, 0);
      else super(...args);
    }
  }
  return vm.runInNewContext(script, {
    location: { origin: domain, pathname: path },
    window: win,
    Date: Today,
    getComputedStyle: () => ({ visibility: "visible" }),
    document: {
      readyState: "complete",
      body: {},
      querySelector: () => login,
      querySelectorAll: () => (duplicate ? [a, a, b] : [a, b]),
    },
  });
}
test("Gemini Web reads explicit percentages and age without guessing resets", () => {
  const r = run();
  assert.equal(r.current, 0);
  assert.equal(r.week, 100);
  assert.equal(r.age, 6);
  assert.equal(r.reset, null);
  assert.equal(r.weekReset, null);
  assert.deepEqual(Object.keys(r).sort(), [
    "age",
    "current",
    "reset",
    "week",
    "weekReset",
  ]);
});
test("Chinese, midnight and year rollover on an account-specific usage route", () => {
  const r = run({
    cn: true,
    path: "/u/2/usage/",
    cur: "已用 9% 重置 上午12:20",
    week: "已使用 70% 1月2日 下午3:10 重置",
    age: "刚刚更新",
  });
  assert.equal(r.age, 0);
  assert.equal(r.week, 70);
  assert.equal(r.current, 9);
  assert.equal(r.reset, +new Date(2027, 0, 1, 0, 20));
  assert.equal(r.weekReset, +new Date(2027, 0, 2, 15, 10));
});
test("reject missing, fractional, hidden and ambiguous values", () => {
  for (const opts of [
    { cur: "" },
    { week: "9.5% used" },
    { week: "101% used" },
    { week: "1000% used" },
    { cur: "8% used 12% used" },
    { hidden: true },
    { duplicate: true },
  ])
    assert.equal(run(opts), null);
});
test("reject other origins, app pages and sign-in forms", () => {
  for (const opts of [
    { domain: "https://example.invalid" },
    { path: "/app/" },
    { path: "/u/a/usage" },
  ])
    assert.equal(run(opts), null);
  assert.equal(run({ login: true }).phase, "signed-out");
});

test("A stale unsupported timestamp does not become fresh", () => {
  assert.equal(run({ age: "Updated 1 hour ago" }), null);
  assert.equal(run({ age: "2 小时前更新" }), null);
  assert.equal(run({ age: "" }).age, null);
  assert.equal(
    run({ cur: "Reset at 11:45 PM or 11:50 PM 8% used" }).reset,
    null,
  );
});

test("A nested or localized update label cannot promote an old observation", () => {
  assert.equal(run({ age: "Updated 2 hours ago", nested: true }), null);
  assert.equal(run({ age: "Last updated 2 hours ago" }), null);
  assert.equal(run({ age: "上次更新：2小时前" }), null);
  assert.equal(
    run({ age: "Last updated 18 minutes ago", nested: true }).age,
    18,
  );
  assert.equal(run({ age: "上次更新：6分钟前", nested: true }).age, 6);
});
test("Unknown day periods do not create plausible but incorrect resets", () => {
  assert.equal(
    run({
      cur: "已用 8% 重置 凌晨 12:30",
      week: "已用 31% 重置 1月1日 晚上 9:00",
    }).weekReset,
    null,
  );
  assert.equal(run({ cur: "已用 8% 重置 晚上 1:00" }).reset, null);
});

test("Resolve a timestamp once across its wrapper and split child labels", () => {
  assert.equal(run({ nested: true, age: "Last updated 6 minutes ago" }).age, 6);
  assert.equal(run({ nested: true, age: "上次更新：9分钟前" }).age, 9);
  assert.equal(run({ nested: true, age: "Last updated 2 hours ago" }), null);
});

test("A minutes child never hides an hour or an ambiguous timestamp", () => {
  for (const age of [
    "1 小时 2 分钟前更新",
    "上次更新：1 小时 2 分钟前",
    "Updated 1 hour 2 minutes ago",
    "Updated in 2 minutes",
    "2 分钟后更新",
    "1 天 2 分钟前更新",
    "1 小时前",
    "1天前",
    "１ 小时零 2 分钟前更新",
    "1 week Updated 2 minutes ago",
    "Last updated 2 minutes ago Updated just now",
  ])
    assert.equal(run({ age, nested: true }), null, age);
});
test("A complete split minutes-only timestamp still supplies its age", () => {
  for (const age of [
    "2 分钟前更新",
    "上次更新： 2 分钟前",
    "LAST UPDATED  2 Minutes ago",
  ])
    assert.equal(run({ age, nested: true }).age, 2, age);
});

test("Page headings, header wrappers and explanatory notes do not break timestamps", () => {
  const block = (tag, text, children = []) => {
    const node = {
      nodeType: 1,
      tagName: tag,
      childElementCount: children.length,
      textContent: text,
      innerText: text,
      children,
      childNodes: children,
      closest: () => null,
      getClientRects: () => [1],
      querySelector: () => null,
      contains: (el) =>
        children.some((c) => c === el || (c.contains && c.contains(el))),
    };
    for (const c of children) c.parentElement = node;
    return node;
  };
  const l1 = block("H3", "当前用量");
  const r1 = block("DIV", "当前用量 已用 12%", [l1]);
  const l2 = block("H3", "每周限额");
  const r2 = block("DIV", "每周限额 已使用 34%", [l2]);
  const section = block("SECTION", "", [r1, r2]);
  const header = block("HEADER", "", [
    block("H1", "Gemini 应用使用量"),
    block("SPAN", "Updated 4"),
    block("SPAN", "minutes ago"),
    block("BUTTON", "Refresh"),
  ]);
  const note = block("P", "当前用量限额每 5 小时自动更新");
  const main = block("MAIN", "", [header, section, note]);
  main.parentElement = { nodeType: 1 };
  const win = {};
  win.top = win;
  const r = vm.runInNewContext(script, {
    location: { origin: "https://gemini.google.com", pathname: "/usage" },
    window: win,
    Date,
    getComputedStyle: () => ({ visibility: "visible" }),
    document: {
      readyState: "complete",
      body: { contains: () => true },
      querySelector: () => null,
      querySelectorAll: () => [l1, l2],
    },
  });
  assert.deepEqual(
    { ...r },
    {
      current: 12,
      week: 34,
      reset: null,
      weekReset: null,
      age: 4,
    },
  );
});
