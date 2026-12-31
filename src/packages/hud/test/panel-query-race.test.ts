import assert from "node:assert/strict";
import test from "node:test";
import { canReplaceLatest, rememberCachedQuery } from "../src/panel-answers.ts";

test("canReplaceLatest orders by epoch first and monotonic request sequence within an epoch", () => {
  assert.equal(canReplaceLatest(undefined, { epoch: 0, seq: 1 }), true);
  assert.equal(
    canReplaceLatest({ epoch: 0, seq: 2 }, { epoch: 0, seq: 1 }),
    false,
    "late response from an older request in the same epoch must not overwrite a newer answer",
  );
  assert.equal(
    canReplaceLatest({ epoch: 0, seq: 15 }, { epoch: 1, seq: 16 }),
    true,
    "a respawned Core epoch starting back at revision 0 replaces the previous epoch once resolved",
  );
  assert.equal(
    canReplaceLatest({ epoch: 1, seq: 16 }, { epoch: 0, seq: 99 }),
    false,
    "late response from a retired epoch must never overwrite the active epoch",
  );
});

test("a late rejection leaves the replacement for the same key cached", async () => {
  const cache = new Map<string, Promise<unknown>>();
  let rejectOld!: (error: Error) => void;
  const oldPromise = new Promise((_resolve, reject) => {
    rejectOld = reject;
  });
  rememberCachedQuery(cache, "k0", oldPromise, 1);
  rememberCachedQuery(cache, "k1", Promise.resolve("a"), 1);
  assert.equal(cache.has("k0"), false);
  const replacement = Promise.resolve("fresh");
  rememberCachedQuery(cache, "k0", replacement, 1);
  rejectOld(new Error("old engine timed out"));
  await Promise.allSettled([oldPromise]);
  assert.equal(cache.get("k0"), replacement);
});
