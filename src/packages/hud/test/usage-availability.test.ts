import { test } from "node:test";
import assert from "node:assert/strict";
import {
  knownTokens,
  ledgerKnown,
  runningSessions,
  usageUnavailable,
} from "../src/usage-availability.ts";

// TRAE and TRAE CN answer the HUD only through their hooks: Core sends every
// such row `usageStatus: "unavailable"` with tokens 0 as a wire sentinel
// (crates/core/src/hook_events.rs `extra_sessions`). The panel must not read
// that zero as a measurement.

test("a hook-only client's zero tokens are unmeasured, not zero", () => {
  const trae = { tokens: 0, usageStatus: "unavailable" };
  assert.equal(usageUnavailable(trae), true);
  assert.equal(knownTokens(trae), null);
});

test("a client the ledger reads keeps its own count, zero included", () => {
  const idle = { tokens: 0 };
  assert.equal(usageUnavailable(idle), false);
  assert.equal(knownTokens(idle), 0);
  assert.equal(knownTokens({ tokens: 1234, usageStatus: "recorded" }), 1234);
});

test("a hook-only client's own turn reading is a measurement, not a sentinel", () => {
  // TRAE CN now reports its own metered turn: the flag still marks the client
  // as one the ledger cannot meter, but the counted tokens are real and shown.
  const measured = {
    source: "trae-cn",
    tokens: 2_100_000,
    usageStatus: "unavailable",
  };
  assert.equal(usageUnavailable(measured), false);
  assert.equal(knownTokens(measured), 2_100_000);
});

test("the sessions heading counts the sessions that work now", () => {
  assert.equal(
    runningSessions([
      { state: "running" },
      { state: "waiting" },
      { state: "idle" },
      { state: "running" },
    ]),
    2,
  );
  assert.equal(runningSessions([]), 0);
});

test("a ledger total of zero is unknown when nothing was ever observed", () => {
  // TRAE CN's statistics: no usage facts for the selected client, so the
  // coverage says so and nothing was observed: the total is not a zero.
  assert.equal(
    ledgerKnown(
      {
        state: "partial",
        observedFrom: null,
        notice:
          "No recorded usage facts are available for at least one selected source.",
      },
      0,
    ),
    false,
  );
  // A client that reports no usage at all.
  assert.equal(
    ledgerKnown({ state: "unavailable", observedFrom: null, notice: null }, 0),
    false,
  );
  // A range with nothing in it, from a client the ledger does read.
  assert.equal(
    ledgerKnown({ state: "complete", observedFrom: null, notice: null }, 0),
    true,
  );
  // Usage anywhere in the range keeps the real figure.
  assert.equal(
    ledgerKnown(
      { state: "partial", observedFrom: "2026-12-31T00:00:00Z", notice: null },
      40,
    ),
    true,
  );
  assert.equal(
    ledgerKnown(
      { state: "partial", observedFrom: "2026-12-31T00:00:00Z", notice: null },
      0,
    ),
    true,
  );
});

test("another client with an unavailable count keeps its status", () => {
  assert.equal(
    knownTokens({ source: "other", usageStatus: "unavailable", tokens: 120 }),
    null,
  );
});
