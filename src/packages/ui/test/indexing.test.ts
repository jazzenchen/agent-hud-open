import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { addCatalog } from "../src/format.ts";
import { indexingText } from "../src/text/indexing.ts";

const locales = join(import.meta.dirname, "../../protocol/locales");
for (const language of ["en", "zh-Hans"] as const)
  addCatalog(
    language,
    JSON.parse(readFileSync(join(locales, `${language}.json`), "utf8")),
  );

const now = new Date(2026, 10, 6, 12);
const at = (year: number, month: number, day: number, hour = 9) =>
  new Date(year, month, day, hour).toISOString();

test("nothing shows outside a run", () => {
  assert.equal(indexingText(undefined, "en"), null);
  assert.equal(
    indexingText({ kind: null, bytesDone: 1, bytesTotal: 2 }, "en"),
    null,
  );
});

test("a run says how far back it has read, by day", () => {
  const facts = {
    kind: "reindex",
    oldestLogAt: at(2026, 4, 7),
    readBackTo: at(2026, 8, 12, 23),
  };
  assert.deepEqual(indexingText(facts, "en", now), {
    fraction: 55 / 184,
    title: "Reading your history again · back to Sep 12",
    days: "55 of 184 days",
    detail:
      "Your logs go back to May 7 · tokens and costs are incomplete until it finishes",
  });
  const zh = indexingText({ ...facts, kind: "first" }, "zh-Hans", now);
  assert.equal(zh?.title, "正在读取历史记录 · 已读到 9月12日");
  assert.equal(zh?.days, "55/184 天");
  assert.equal(zh?.detail, "日志可追溯到 5月7日 · 完成前 Token 和费用不完整");
});

test("a first run starts at today and names another year", () => {
  const text = indexingText(
    {
      kind: "first",
      oldestLogAt: at(2025, 9, 7),
      readBackTo: at(2026, 10, 6, 8),
    },
    "en",
    now,
  );
  assert.equal(text?.fraction, 0);
  assert.equal(text?.title, "Reading your history · back to Nov 6");
  assert.match(text?.detail ?? "", /^Your logs go back to Oct 7, 2025 · /);
});

test("a run shows less than 100% until the core ends it", () => {
  const text = indexingText(
    { kind: "reindex", oldestLogAt: at(2026, 4, 7), readBackTo: null },
    "zh-Hans",
    now,
  );
  assert.equal(text?.fraction, 0.99);
  assert.equal(text?.title, "正在重新读取历史记录 · 已读到 5月7日");
});

test("without days it falls back on bytes", () => {
  assert.deepEqual(
    indexingText({ kind: "reindex", bytesDone: 450, bytesTotal: 1_000 }, "en"),
    {
      fraction: 0.45,
      title: "Reading your history again",
      days: "",
      detail: "Tokens and costs are incomplete until it finishes",
    },
  );
  assert.equal(
    indexingText({ kind: "first", bytesDone: 0, bytesTotal: 0 }, "zh-Hans")
      ?.title,
    "正在读取历史记录",
  );
});

test("byte progress moves within a day and identifies the last read", () => {
  const text = indexingText(
    {
      kind: "reindex",
      bytesDone: 2_500_000_000,
      bytesTotal: 10_000_000_000,
      oldestLogAt: at(2025, 9, 7),
      readBackTo: now.toISOString(),
      pending: 42,
      startedAtMs: now.getTime() - 3_725_000,
      recentRead: { agent: "Codex", title: "工作台" },
    },
    "zh-Hans",
    now,
  );
  assert.equal(text?.fraction, 0.25);
  assert.equal(text?.status, "2.5 / 10 GB · 剩余 42 项 · 已用 01:02:05");
  assert.equal(text?.recent, "最近读取：Codex · 工作台");
});

test("database-only work never invents a missing day or session", () => {
  const text = indexingText(
    {
      kind: "reindex",
      oldestLogAt: at(2026, 10, 5),
      readBackTo: null,
      pending: 1,
      recentRead: { agent: "Antigravity" },
    },
    "en",
    now,
  );
  assert.equal(text?.days, "2 of 2 days");
  assert.equal(text?.recent, "Last read: Antigravity");
});
