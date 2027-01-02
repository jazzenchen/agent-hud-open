import { test } from "node:test";
import assert from "node:assert/strict";
import {
  percent,
  percent1,
  share,
  tokensInOut,
  tokensShort,
} from "../src/format.ts";
import { roundHalfAway } from "../src/format/numbers.ts";

test("tokensShort truncates below 1k and formats k, M, and B with one decimal under 10", () => {
  const cases: [number, string][] = [
    [0, "0"],
    [950, "950"],
    [999.9, "999"],
    [-5.9, "-5"],
    [1000, "1.0k"],
    [1049, "1.0k"],
    [1050, "1.1k"],
    [1250, "1.2k"],
    [1260, "1.3k"],
    [9949, "9.9k"],
    [9950, "9.9k"],
    [9999, "10k"],
    [10_000, "10k"],
    [12_500, "12k"],
    [13_500, "14k"],
    [48_000, "48k"],
    [999_499, "999k"],
    [1_000_000, "1.0M"],
    [1_250_000, "1.2M"],
    [2_400_000, "2.4M"],
    [12_500_000, "12M"],
    [1_000_000_000, "1.0B"],
    [5_036_000_000, "5.0B"],
    [15_500_000_000, "16B"],
    [1_200_000_000_000, "1200B"],
  ];
  for (const [tokens, expected] of cases) {
    assert.equal(tokensShort(tokens), expected, String(tokens));
  }
});

test("tokensShort promotes values that round up to 1000 into the next unit", () => {
  const cases: [number, string][] = [
    [999_500, "1.0M"],
    [999_999, "1.0M"],
    [999_500_000, "1.0B"],
    [999_999_999, "1.0B"],
  ];
  for (const [tokens, expected] of cases) {
    assert.equal(tokensShort(tokens), expected, String(tokens));
  }
});

test("tokensInOut formats input and output token counts with directional arrows", () => {
  assert.equal(tokensInOut(48_000, 12_000), "48k ↓ 12k ↑");
  assert.equal(tokensInOut(950, 1260), "950 ↓ 1.3k ↑");
  assert.equal(tokensInOut(0, 0), "0 ↓ 0 ↑");
});

test("roundHalfAway rounds half away from zero for positive and negative numbers", () => {
  const cases: [number, number][] = [
    [0, 0],
    [0.4, 0],
    [0.5, 1],
    [1.5, 2],
    [2.5, 3],
    [72.4, 72],
    [-0.5, -1],
    [-1.5, -2],
    [-2.5, -3],
    [-72.4, -72],
  ];
  for (const [value, expected] of cases) {
    assert.equal(roundHalfAway(value), expected, String(value));
  }
});

test("percent rounds half away from zero with no decimals", () => {
  const cases: [number, string][] = [
    [-1.5, "-2%"],
    [-0.4, "0%"],
    [0, "0%"],
    [0.5, "1%"],
    [1.5, "2%"],
    [2.5, "3%"],
    [6.6, "7%"],
    [72.4, "72%"],
    [99.5, "100%"],
  ];
  for (const [value, expected] of cases) {
    assert.equal(percent(value), expected, String(value));
  }
});

test("percent1 formats one decimal using exact binary rounding half to even", () => {
  const cases: [number, string][] = [
    [0, "0.0%"],
    [0.05, "0.1%"],
    [6.2, "6.2%"],
    [6.25, "6.2%"],
    [6.75, "6.8%"],
    [99.95, "100.0%"],
    [-1.25, "-1.2%"],
  ];
  for (const [value, expected] of cases) {
    assert.equal(percent1(value), expected, String(value));
  }
});

test("share formats percentages, guards zero denominator, and shows <1% for tiny positive shares", () => {
  const cases: [number, number, string][] = [
    [0, 0, "0%"],
    [0, 1000, "0%"],
    [1, 1000, "<1%"],
    [4, 1000, "<1%"],
    [5, 1000, "1%"],
    [12, 1000, "1%"],
    [500, 1000, "50%"],
    [1000, 1000, "100%"],
    [-1, 100, "-1%"],
  ];
  for (const [part, whole, expected] of cases) {
    assert.equal(share(part, whole), expected, `${part}/${whole}`);
  }
});
