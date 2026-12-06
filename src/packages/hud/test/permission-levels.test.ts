import assert from "node:assert/strict";
import test from "node:test";
import type { InspectTargets } from "@agent-hud/protocol";
import { levelOf, levelsOf } from "../src/inspect/permission-levels.ts";

const targets = {
  sessions: [],
  starts: [
    {
      client: "claude",
      folders: [],
      withoutFolder: true,
      permissions: [
        { id: "auto", name: "Auto mode", neverAsks: true },
        { id: "default", name: "Ask before edits", default: true },
        { id: "plan", name: "Plan mode" },
      ],
    },
    { client: "cursor", folders: [], withoutFolder: true },
  ],
} as unknown as InspectTargets;

test("modes that never ask come last, and a start without modes has none", () => {
  assert.deepEqual(
    levelsOf(targets, "claude").map((level) => level.id),
    ["default", "plan", "auto"],
  );
  assert.deepEqual(levelsOf(targets, "cursor"), []);
});

test("a new session starts in the mode chosen, else the agent's default", () => {
  const levels = levelsOf(targets, "claude");
  const base = { kind: "new", client: "claude", folder: "" } as const;
  assert.equal(levelOf(base, levels)?.id, "default");
  assert.equal(levelOf({ ...base, permission: "plan" }, levels)?.id, "plan");
  assert.equal(levelOf({ ...base, permission: "gone" }, levels)?.id, "default");
});
