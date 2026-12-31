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
