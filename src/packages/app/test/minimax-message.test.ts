// The message card for a MiniMax Code session shows only where its command
// line is drivable now: on a machine without the `mcode` launcher the card
// would sit above the session's usage figures for nothing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { minimaxMessageShown } from "../src/sessions/minimax-message.ts";

test("the message card hides while the launcher is unavailable", () => {
  assert.equal(
    minimaxMessageShown({ ready: false, note: "mcode was not found" }),
    false,
  );
  assert.equal(minimaxMessageShown({ ready: false, note: null }), false);
  // The answer is still on its way: the card waits with it.
  assert.equal(minimaxMessageShown(null), false);
});

test("the message card shows when the launcher is available", () => {
  assert.equal(minimaxMessageShown({ ready: true, note: null }), true);
});
