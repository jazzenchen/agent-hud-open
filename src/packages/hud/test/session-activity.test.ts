import { test } from "node:test";
import assert from "node:assert/strict";
import { session } from "@agent-hud/protocol/test-fixtures";
import {
  activityOf,
  hasActivity,
  panelSessions,
} from "../src/panel/session-activity.ts";

test("only confirmed activity brings a root above the last-message page", () => {
  const history = [
    session("one", { state: "waiting" }),
    session("two", { state: "running" }),
  ];
  const root = session("three", {
    hookActivity: {
      state: null,
      children: [{ id: "worker", name: "Tests", state: "running" }],
    },
  });
  assert.equal(hasActivity(history[0].hookActivity, "waiting"), false);
  assert.equal(hasActivity(root.hookActivity, "running"), true);
  assert.deepEqual(
    panelSessions(history, [...history, root], 2, undefined, true),
    [root, history[0]],
  );
  assert.deepEqual(
    panelSessions(history, [...history, root], 2, undefined, false),
    history,
  );
});

test("source and client switches apply before ranking, matching session ids stay separate", () => {
  const active = session("s", {
    clientId: "codex-desktop",
    hookActivity: {
      state: "running",
      children: [{ id: "worker", name: "Tests", state: "waiting" }],
    },
  });
  const other = session("s", { source: "claude" });
  assert.ok(hasActivity(active.hookActivity, "waiting"));
  assert.ok(hasActivity(active.hookActivity, "running"));
  assert.equal(
    activityOf(active, { "codex-desktop": { live: false } }, true),
    undefined,
  );
  assert.deepEqual(
    panelSessions([other, session("s")], [active], 3, undefined, true),
    [active, other],
  );
});
