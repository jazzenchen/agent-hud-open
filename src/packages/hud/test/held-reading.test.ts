import { test } from "node:test";
import assert from "node:assert/strict";
import { heldUsed, liveWindow, windowReading } from "../src/held-reading.ts";

const now = Date.parse("2026-11-01T12:00:00Z");
const window = (
  usedPercent: number | null,
  status: string,
  resetAt: string,
) => ({
  usedPercent,
  status,
  resetAt,
});

test("a confirmed spendable account takes its number from the remaining grant", () => {
  const spent = {
    ...window(100, "critical", "2099-01-01T00:00:00Z"),
    allModels: true,
  };
  const left = window(44, "normal", "2099-01-01T00:00:00Z");
  assert.equal(windowReading([spent, left], now).used, 100);
  const alternative = { ...spent, accountExhausted: false };
  assert.equal(windowReading([alternative, left], now).used, 44);
  assert.equal(windowReading([alternative], now).used, 100);
});

test("a failed read holds the tightest window that has not reset", () => {
  assert.equal(
    heldUsed(
      [
        window(12, "stale", "2026-11-01T13:00:00Z"),
        window(97, "stale", "2026-11-03T12:00:00Z"),
        window(100, "stale", "2026-11-01T11:00:00Z"),
      ],
      now,
    ),
    97,
  );
});

test("a live window stands for the mark, so nothing is held", () => {
  assert.equal(
    heldUsed(
      [
        window(12, "normal", "2026-11-01T13:00:00Z"),
        window(97, "stale", "2026-11-03T12:00:00Z"),
      ],
      now,
    ),
    null,
  );
});

test("windows that reset since, or never had a number, hold nothing", () => {
  assert.equal(
    heldUsed(
      [
        window(97, "stale", "2026-11-01T11:00:00Z"),
        window(null, "stale", "2026-11-03T12:00:00Z"),
      ],
      now,
    ),
    null,
  );
  assert.equal(heldUsed([], now), null);
});

test("a live window whose reset has passed no longer stands for the mark (Open #90)", () => {
  const expired = window(100, "critical", "2026-11-01T11:00:00Z");
  assert.equal(liveWindow(expired, now), false);
  assert.equal(
    liveWindow(window(40, "normal", "2026-11-01T15:00:00Z"), now),
    true,
  );
  assert.equal(
    heldUsed([expired, window(70, "stale", "2026-11-03T12:00:00Z")], now),
    70,
  );
});
