import assert from "node:assert/strict";
import test from "node:test";
import {
  canReplaceLatest,
  observeMethodRevision,
  rememberCachedQuery,
  type MethodEpochState,
  type ReaderRevisionStamp,
} from "../src/panel-answers.ts";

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

test("observeMethodRevision bumps epoch once across simultaneously mounted readers and tolerates deferred MeasuringCopy lag", () => {
  let state: MethodEpochState = {
    epoch: 0,
    maxRevision: undefined,
    mounted: 2,
    wasEmpty: true,
  };
  let primary: ReaderRevisionStamp | undefined;
  let measuring: ReaderRevisionStamp | undefined;

  // Both readers mount at rev 1, then primary advances to rev 5 while measuring lags at rev 4.
  ({ state, stamp: primary } = observeMethodRevision(state, 1, primary));
  ({ state, stamp: measuring } = observeMethodRevision(state, 1, measuring));
  ({ state, stamp: primary } = observeMethodRevision(state, 5, primary));
  const lagged = observeMethodRevision(state, 4, measuring);
  assert.equal(lagged.bumped, false);
  assert.equal(lagged.activeEpoch, 0);
  ({ state, stamp: measuring } = lagged);
  ({ state, stamp: measuring } = observeMethodRevision(state, 5, measuring));

  // Core respawns while BOTH readers stay mounted (5 -> 0):
  // primary bumps epoch 0 -> 1; measuring (even if frozen at 5 for one deferred render, then 0)
  // must NOT bump epoch 1 -> 2.
  const firstReset = observeMethodRevision(state, 0, primary);
  assert.equal(firstReset.bumped, true);
  assert.equal(firstReset.activeEpoch, 1);
  ({ state, stamp: primary } = firstReset);

  const frozenDeferred = observeMethodRevision(state, 5, measuring);
  assert.equal(frozenDeferred.bumped, false);
  assert.equal(frozenDeferred.activeEpoch, 0);
  assert.equal(frozenDeferred.state.maxRevision, 0);
  ({ state, stamp: measuring } = frozenDeferred);

  const siblingReset = observeMethodRevision(state, 0, measuring);
  assert.equal(siblingReset.bumped, false);
  assert.equal(siblingReset.activeEpoch, 1);
  assert.equal(siblingReset.state.epoch, 1);
  ({ state, stamp: measuring } = siblingReset);

  // Advance to rev 8, unmount all panels (wasEmpty = true), respawn to rev 0, then remount.
  ({ state, stamp: primary } = observeMethodRevision(state, 8, primary));
  state = { ...state, mounted: 1, wasEmpty: true };
  const remounted = observeMethodRevision(state, 0, undefined);
  assert.equal(remounted.bumped, true);
  assert.equal(remounted.state.epoch, 2);
  assert.equal(remounted.state.maxRevision, 0);
});

test("rememberCachedQuery does not delete a newer replacement entry when an evicted promise rejects late", async () => {
  const cache = new Map<string, { promise: Promise<unknown>; id: number }>();
  let rejectOld!: (error: Error) => void;
  const oldPromise = new Promise((_resolve, reject) => {
    rejectOld = reject;
  });
  const first = { promise: oldPromise, id: 1 };
  rememberCachedQuery(cache, "k0", first, 2);
  rememberCachedQuery(cache, "k1", { promise: Promise.resolve("a"), id: 2 }, 2);
  // Evicts "k0" (maxEntries = 2).
  rememberCachedQuery(cache, "k2", { promise: Promise.resolve("b"), id: 3 }, 2);
  assert.equal(cache.has("k0"), false);

  // Re-insert a fresh entry under the same key "k0".
  const replacement = { promise: Promise.resolve("fresh"), id: 4 };
  rememberCachedQuery(cache, "k0", replacement, 3);
  assert.equal(cache.get("k0"), replacement);

  // Now the old evicted promise rejects: it must NOT delete the replacement entry.
  rejectOld(new Error("old engine timed out"));
  await Promise.allSettled([oldPromise]);
  assert.equal(cache.get("k0"), replacement);
});
