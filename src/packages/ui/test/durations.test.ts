import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  addCatalog,
  age,
  countdown,
  countdownCompact,
  countdownRough,
  forecast,
  waited,
} from "../src/format.ts";

const zhCatalog = JSON.parse(
  readFileSync(
    join(import.meta.dirname, "../../protocol/locales/zh-Hans.json"),
    "utf8",
  ),
);
addCatalog("zh-Hans", zhCatalog);

test("countdown and countdownCompact clamp negatives, round half away, and pad hours", () => {
  const cases: [number, string, string][] = [
    [-500, "0m", "0m"],
    [-0.6, "0m", "0m"],
    [0, "0m", "0m"],
    [59.4, "0m", "0m"],
    [59.5, "1m", "1m"],
    [3599.4, "59m", "59m"],
    [3599.5, "1h 00m", "1h00m"],
    [7260, "2h 01m", "2h01m"],
    [8040, "2h 14m", "2h14m"],
    [90000, "25h 00m", "25h00m"],
  ];
  for (const [seconds, expected, compact] of cases) {
    assert.equal(countdown(seconds), expected, String(seconds));
    assert.equal(countdownCompact(seconds), compact, String(seconds));
  }
});

test("countdownRough drops zero minutes on whole hours and keeps countdown otherwise", () => {
  const cases: [number, string][] = [
    [-10, "0m"],
    [0, "0m"],
    [1800, "30m"],
    [3599.4, "59m"],
    [3599.5, "1h"],
    [3600, "1h"],
    [3659, "1h"],
    [3660, "1h 01m"],
    [7200, "2h"],
    [7260, "2h 01m"],
  ];
  for (const [seconds, expected] of cases) {
    assert.equal(countdownRough(seconds), expected, String(seconds));
  }
});

test("age clamps negatives, truncates fractions, and switches at unit boundaries", () => {
  const cases: [number, string, string][] = [
    [-5, "0s ago", "0s 前"],
    [0, "0s ago", "0s 前"],
    [59.9, "59s ago", "59s 前"],
    [60, "1m ago", "1m 前"],
    [60.9, "1m ago", "1m 前"],
    [3599, "59m ago", "59m 前"],
    [3600, "1h ago", "1h 前"],
    [86399, "23h ago", "23h 前"],
    [86400, "1d ago", "1d 前"],
    [172800, "2d ago", "2d 前"],
  ];
  for (const [seconds, en, zh] of cases) {
    assert.equal(age(seconds, "en"), en, String(seconds));
    assert.equal(age(seconds, "zh-Hans"), zh, String(seconds));
  }
});

test("waited truncates sub-minute waits and switches to compact format at one minute", () => {
  const cases: [number, string][] = [
    [-10, "0s"],
    [0, "0s"],
    [42, "42s"],
    [59.99, "59s"],
    [60, "1m"],
    [180, "3m"],
    [3600, "1h00m"],
    [3900, "1h05m"],
  ];
  for (const [seconds, expected] of cases) {
    assert.equal(waited(seconds), expected, String(seconds));
  }
});

test("forecast rounds up to whole minutes, omits zero minutes, and caps at Int32 max", () => {
  const cases: [number, string, string][] = [
    [0, "0m", "0分"],
    [1, "1m", "1分"],
    [59.5, "1m", "1分"],
    [60, "1m", "1分"],
    [61, "2m", "2分"],
    [3600, "1h", "1小时"],
    [3660, "1h 1m", "1小时1分"],
    [7200, "2h", "2小时"],
    [8040.5, "2h 15m", "2小时15分"],
    [2_147_483_647 * 60, "35791394h 7m", "35791394小时7分"],
    [1e15, "35791394h 7m", "35791394小时7分"],
  ];
  for (const [seconds, en, zh] of cases) {
    assert.equal(forecast(seconds, "en"), en, String(seconds));
    assert.equal(forecast(seconds, "zh-Hans"), zh, String(seconds));
  }
});
