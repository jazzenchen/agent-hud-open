// What a control of an agent's own reads: the collections a repeat goes over,
// the items it picks, its placeholders filled in and its conditions.
import { test } from "node:test";
import assert from "node:assert/strict";
import "./catalogs.ts";
import {
  provider,
  quota,
  snapshotWith,
} from "@agent-hud/protocol/test-fixtures";
import type { Snapshot } from "@agent-hud/protocol";
import {
  fill,
  heldSections,
  holds,
  initialState,
  nextOption,
  pick,
  readsTime,
  type Scope,
} from "../src/panel/custom/custom-data.ts";
import {
  collections,
  tokenGlobals,
  windowKind,
} from "../src/panel/custom/custom-collections.ts";

const now = Date.parse("2026-11-04T10:00:00Z");
const sessionFields = {
  model: "",
  cwd: null,
  cost: null,
  contextPercent: null,
  logPath: null,
  parentId: null,
};
const snapshot = snapshotWith({
  quotas: [
    {
      id: "claude:a:claude-session",
      accountId: "claude:a",
      account: "me@example.com",
      vendor: "claude",
      name: "Current session",
      shortLabel: "5h",
      usedPercent: 12,
      status: "normal",
      resetAt: "2026-11-04T12:14:00Z",
    },
    {
      id: "claude:a:claude-weekly",
      accountId: "claude:a",
      account: "me@example.com",
      vendor: "claude",
      name: "Weekly limit",
      shortLabel: "Weekly",
      usedPercent: 79,
      status: "warning",
      resetAt: "2026-11-09T10:00:00Z",
    },
    {
      id: "codex:b:codex",
      accountId: "codex:b",
      account: "me",
      vendor: "codex",
      name: "Weekly limit",
      shortLabel: "Weekly",
      usedPercent: 91,
      status: "critical",
      resetAt: null,
    },
  ],
  billing: [
    {
      id: "ds:CNY",
      accountId: "ds",
      vendor: "deepseek",
      label: "API balance",
      notice: null,
      amount: 8.85,
      currency: "CNY",
      level: "warning",
      metrics: {
        periods: {
          day: {
            from: "2026-11-03T10:00:00Z",
            to: "2026-11-04T10:00:00Z",
            hours: 24,
            cost: { amount: 3.2, currency: "CNY" },
            burnRate: null,
            runsOutAt: null,
            replyRate: null,
            consumed: null,
            tokensPerHour: null,
            series: [],
            coverage: { complete: true, notice: null },
          },
        },
      },
    },
  ],
  accounts: [
    {
      id: "claude:a",
      provider: "claude",
      label: "Personal",
      name: "Personal",
      planLabel: "Ultra",
      plan: "Ultra",
      checkedAt: null,
      stale: false,
    },
  ],
  providers: [
    provider("claude", { name: "Claude Code" }),
    provider("codex", { name: "Codex" }),
    provider("cursor", { name: "Cursor", detected: false }),
  ],
  sessions: [
    {
      ...sessionFields,
      id: "s1",
      source: "claude",
      title: "Build the dashboard",
      state: "running",
      updatedAt: "2026-11-04T09:58:00Z",
      lastMessageAt: "2026-11-04T09:58:00Z",
      tokens: 1_200_000,
    },
    {
      ...sessionFields,
      id: "s2",
      source: "claude-code",
      title: "Fix the tests",
      state: "idle",
      updatedAt: "2026-11-04T08:00:00Z",
      tokens: 4_000,
    },
    {
      ...sessionFields,
      id: "s3",
      source: "codex",
      title: "Review",
      state: "running",
      updatedAt: "2026-11-04T09:00:00Z",
      tokens: 50,
    },
  ],
});
const all = collections(snapshot);
const scope = (extra: Partial<Scope> = {}): Scope => ({
  items: [],
  state: {},
  now,
  language: "en",
  calendar: { timeZone: "UTC", firstWeekday: 1 },
  ...extra,
});

test("a window's kind is the same on every computer", () => {
  assert.equal(windowKind(snapshot.quotas[0]), "claude-session");
  assert.equal(
    windowKind(
      quota({
        id: "x",
        accountId: "acct1",
        legacyWindowId: "acct1/claude-weekly",
      }),
    ),
    "claude-weekly",
  );
  assert.equal(
    windowKind(
      quota({
        id: "antigravity:aaaa:gemini-5h",
        vendor: "antigravity",
        windowKey: "antigravity:gemini-5h",
        accountId: "acct1",
      }),
    ),
    "gemini-5h",
  );
  assert.deepEqual(
    all.windows.map((w) => w.used),
    [0.12, 0.79, 0.91],
  );
});

test("agents count their sessions under every name they go by", () => {
  assert.deepEqual(
    all.agents.map((a) => [a.id, a.sessions, a.running]),
    [
      ["claude", 2, 1],
      ["codex", 1, 1],
    ],
  );
});

test("an agent's tokens are its last 24 hours, none when it made no calls", () => {
  const withRecent = {
    ...snapshot,
    providers: snapshot.providers.map((provider) =>
      provider.id === "codex"
        ? {
            ...provider,
            recent: { tokens: 9_600_000, costs: {}, unpricedTokens: 0 },
          }
        : provider,
    ),
  };
  assert.deepEqual(
    collections(withRecent).agents.map((a) => [a.id, a.tokens]),
    [
      ["claude", 0],
      ["codex", 9_600_000],
    ],
  );
});

test("a repeat picks, sorts and limits", () => {
  const tight = pick(
    all,
    "windows",
    { level: ["warning", "critical"] },
    "-used",
    5,
    scope(),
  );
  assert.deepEqual(
    tight.map((w) => w.id),
    ["codex:b:codex", "claude:a:claude-weekly"],
  );
  const recent = pick(all, "sessions", undefined, "-updatedAt", 2, scope());
  assert.deepEqual(
    recent.map((s) => s.id),
    ["s1", "s3"],
  );
  // An agent matches by its mark, and a state can choose it.
  const chosen = pick(
    all,
    "windows",
    { agent: "{state.agent}" },
    undefined,
    4,
    scope({ state: { agent: "claude-code" } }),
  );
  assert.equal(chosen.length, 2);
});

test("placeholders read the item around them in its own format", () => {
  const [window] = pick(
    all,
    "windows",
    { kind: "claude-session" },
    undefined,
    1,
    scope(),
  );
  const inside = scope({ items: [{ name: "window", item: window }] });
  assert.equal(fill("{window.short} {window.used}", inside), "5h 12%");
  assert.equal(fill("resets in {window.resetsAt}", inside), "resets in 2h 14m");
  assert.equal(fill("{window.used|number}", inside), "0.12");
  const [balance] = all.balances;
  assert.equal(
    fill(
      "{balance.amount} / {balance.cost}",
      scope({ items: [{ name: "balance", item: balance }] }),
    ),
    "¥8.85 / ¥3.20",
  );
  const [session] = all.sessions;
  assert.equal(
    fill(
      "{session.title} · {session.tokens} · {session.updatedAt}",
      scope({ items: [{ name: "session", item: session }] }),
    ),
    "Build the dashboard · 1.2M · 2m ago",
  );
  assert.equal(fill("{nothing.here}", scope()), "—");
});

test("conditions test a value where it stands", () => {
  const [, weekly] = all.windows;
  const inside = scope({
    items: [{ name: "window", item: weekly }],
    state: { tab: "week" },
  });
  assert.equal(holds({ value: "{window.used}", above: 0.7 }, inside), true);
  assert.equal(
    holds({ value: "{window.level}", in: ["critical"] }, inside),
    false,
  );
  assert.equal(holds({ value: "{state.tab}", is: "week" }, inside), true);
  assert.equal(
    holds({ value: "{window.runsOutAt}", present: true }, inside),
    false,
  );
});

test("states start at their defaults and step round", () => {
  const node = {
    state: { tab: { options: ["day", "week", "month"], default: "week" } },
  };
  assert.deepEqual(initialState(node), { tab: "week" });
  assert.equal(nextOption(node, "tab", "month"), "day");
  assert.equal(readsTime({ type: "text", text: "{now.time|clock}" }), true);
  assert.equal(readsTime({ type: "text", text: "{window.used}" }), false);
});

test("a reset reads as the panel's rows write it", () => {
  const at = (iso: string) => ({ resetsAt: iso });
  const read = (iso: string, extra: Partial<Scope> = {}) =>
    fill("{window.resetsAt}", {
      ...scope(extra),
      items: [{ name: "window", item: at(iso) }],
    });
  assert.equal(read("2026-11-04T13:10:00Z"), "3h 10m");
  assert.equal(read("2026-11-10T19:59:00Z"), "Next Tue 19:59");
  assert.equal(
    read("2026-11-10T19:59:00Z", { language: "zh-Hans" }),
    "下周二 19:59",
  );
  assert.equal(read("2026-11-04T10:00:30Z"), "<1m");
  assert.equal(read("2026-11-04T09:00:00Z"), "Pending update");
});

test("a row, column or grid holds sections, a repeat does not", () => {
  assert.deepEqual(
    heldSections({
      type: "row",
      children: [
        { type: "blocks" },
        {
          type: "column",
          children: [{ type: "text" }, { type: "sessions" }],
        },
        { type: "repeat", children: [{ type: "tokens" }] },
      ],
    }),
    ["blocks", "sessions"],
  );
  assert.deepEqual(heldSections({ type: "text" }), []);
});

test("window.remaining and global tokens.* format cleanly", () => {
  const withTotals: Snapshot = {
    ...snapshot,
    totals: {
      total: 1_500_000,
      input: 900_000,
      output: 200_000,
      cacheRead: 300_000,
      cacheWrite: 50_000,
      reasoning: 50_000,
      usd: 12.5,
      cny: 90.25,
    },
    timeline: [
      {
        timestamp: "2026-11-04T08:00:00Z",
        tokens: 200_000,
        input: 200_000,
        output: 0,
        cache: 0,
      },
      {
        timestamp: "2026-11-04T09:00:00Z",
        tokens: 300_000,
        input: 300_000,
        output: 0,
        cache: 0,
      },
      {
        timestamp: "2026-11-01T00:00:00Z",
        tokens: 9_999_999,
        input: 9_999_999,
        output: 0,
        cache: 0,
      },
    ],
  };
  const all = collections(withTotals);
  const first = all.windows[0];
  assert.equal(first.remaining, 0.88);
  const tokens = tokenGlobals(withTotals);
  assert.equal(tokens.day, 500_000);
  assert.equal(tokens.total, 1_500_000);
  assert.equal(tokens.cache, 350_000);
  assert.equal(
    fill("HP {window.remaining} · Today {tokens.day} ({tokens.usd})", {
      ...scope({ tokens }),
      items: [{ name: "window", item: first }],
    }),
    "HP 88% · Today 500k ($12.50)",
  );
});
