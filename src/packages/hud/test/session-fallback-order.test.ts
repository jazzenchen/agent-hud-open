import assert from "node:assert/strict";
import test from "node:test";
import {
  compareFallbackSessions,
  MAX_FUTURE_SKEW_MS,
} from "../src/panel/session-filters.ts";

test("compareFallbackSessions honors the 60s clock-skew boundary and demotes anomalous future or invalid dates", () => {
  const now = Date.parse("2026-12-31T06:00:00.000Z");
  const iso = (ms: number) => new Date(ms).toISOString();
  const rows = [
    {
      id: "corrupted-future",
      source: "claude",
      lastMessageAt: iso(now + 30 * 86_400_000),
      updatedAt: iso(now + 30 * 86_400_000),
    },
    {
      id: "just-over-60s",
      source: "claude",
      lastMessageAt: iso(now + MAX_FUTURE_SKEW_MS + 1),
      updatedAt: iso(now + MAX_FUTURE_SKEW_MS + 1),
    },
    {
      id: "invalid-date",
      source: "claude",
      lastMessageAt: "not-a-timestamp",
      updatedAt: "not-a-timestamp",
    },
    {
      id: "older-valid",
      source: "claude",
      lastMessageAt: iso(now - 120_000),
      updatedAt: iso(now - 120_000),
    },
    {
      id: "current-valid",
      source: "claude",
      lastMessageAt: iso(now - 5_000),
      updatedAt: iso(now - 5_000),
    },
    {
      id: "at-60s-boundary",
      source: "claude",
      lastMessageAt: iso(now + MAX_FUTURE_SKEW_MS),
      updatedAt: iso(now + MAX_FUTURE_SKEW_MS),
    },
  ];

  const ordered = [...rows]
    .sort((a, b) => compareFallbackSessions(a, b, now))
    .map((r) => r.id);

  assert.deepEqual(ordered.slice(0, 3), [
    "at-60s-boundary",
    "current-valid",
    "older-valid",
  ]);
  assert.ok(
    ordered.indexOf("older-valid") < ordered.indexOf("corrupted-future"),
    "valid older session must sort ahead of +30d future timestamp in UI fallback",
  );
  assert.ok(
    ordered.indexOf("older-valid") < ordered.indexOf("just-over-60s"),
    "valid older session must sort ahead of >60s future timestamp",
  );
});
