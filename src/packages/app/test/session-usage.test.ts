import { test } from "node:test";
import assert from "node:assert/strict";
import { usageUnavailable } from "../src/lib/sessions.ts";

// Scope: the per-session measured token count only. TRAE CN keeps no measured
// usage, so Core sends `tokens: 0` with `usageStatus: "unavailable"` (a wire
// sentinel, `hook_events.rs`). A measured client's own count is shown as is.

test("a hook-only row's zero is a sentinel, not a measurement", () => {
  assert.equal(usageUnavailable({ usageStatus: "unavailable" }), true);
  assert.equal(usageUnavailable({}), false);
  assert.equal(usageUnavailable({ usageStatus: "recorded" }), false);
});

test("a measured session keeps its count, zero included", () => {
  // Nothing marks it unavailable: the page reads its own `tokens` (0 or more).
  assert.equal(
    usageUnavailable({ usageStatus: "recorded", tokens: 12_345 }),
    false,
  );
  assert.equal(usageUnavailable({ usageStatus: "recorded", tokens: 0 }), false);
});

test("a TRAE CN row that counted its own turn is measured, not hidden", () => {
  // The flag marks a client the ledger cannot meter; the count comes from the
  // client's own meter, so it is shown rather than replaced by a dash.
  assert.equal(
    usageUnavailable({
      source: "trae-cn",
      usageStatus: "unavailable",
      tokens: 2_100_000,
    }),
    false,
  );
  assert.equal(
    usageUnavailable({
      source: "trae-cn",
      usageStatus: "unavailable",
      tokens: 0,
    }),
    true,
  );
});

test("other clients retain their reported availability", () => {
  assert.equal(
    usageUnavailable({
      source: "other",
      usageStatus: "unavailable",
      tokens: 120,
    }),
    true,
  );
});
