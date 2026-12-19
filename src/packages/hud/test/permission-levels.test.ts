import assert from "node:assert/strict";
import test from "node:test";
import type { InspectTarget, InspectTargets } from "@agent-hud/protocol";
import {
  chosenLevel,
  levelsFor,
  pick,
  stillOffered,
} from "../src/inspect/permission-levels.ts";

const idle = {
  state: "idle",
  title: null,
  folder: null,
  startFolder: null,
  reachable: true,
  reason: "",
  updatedAt: "2026-11-04T10:00:00Z",
} as const;

const targets: InspectTargets = {
  chosen: null,
  sessions: [
    {
      ...idle,
      id: "t1",
      client: "codex",
      permission: "auto",
      permissions: [
        { id: "full-access", name: "Full Access", neverAsks: true },
        { id: "read-only", name: "Read Only" },
        { id: "auto", name: "Auto" },
      ],
    },
    {
      ...idle,
      id: "t2",
      client: "kimi",
      permission: null,
      permissions: [{ id: "plan", name: "Plan" }],
    },
    { ...idle, id: "t3", client: "claude", permission: null, permissions: [] },
  ],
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
};

const fresh = { kind: "new", client: "claude", folder: "" } as const;
const thread = { kind: "session", client: "codex", sessionId: "t1" } as const;

test("modes that never ask come last; a place without modes has none", () => {
  assert.deepEqual(
    levelsFor(targets, fresh).map((level) => level.id),
    ["default", "plan", "auto"],
  );
  assert.deepEqual(
    levelsFor(targets, thread).map((level) => level.id),
    ["read-only", "auto", "full-access"],
  );
  assert.deepEqual(levelsFor(targets, { ...fresh, client: "cursor" }), []);
  assert.deepEqual(
    levelsFor(targets, { kind: "session", client: "claude", sessionId: "t3" }),
    [],
  );
});

test("the mode shown is the one picked, else the one it runs in now", () => {
  assert.equal(chosenLevel(targets, fresh)?.id, "default");
  assert.equal(
    chosenLevel(targets, { ...fresh, permission: "plan" })?.id,
    "plan",
  );
  assert.equal(chosenLevel(targets, thread)?.id, "auto");
  // A session whose mode is not known shows none until one is picked.
  const unknown = { kind: "session", client: "kimi", sessionId: "t2" } as const;
  assert.equal(chosenLevel(targets, unknown), undefined);
});

test("a mode goes with the message only where it changes it", () => {
  assert.equal(pick(targets, thread, "auto").permission, undefined);
  assert.equal(pick(targets, thread, "read-only").permission, "read-only");
  assert.equal(pick(targets, fresh, "default").permission, undefined);
  const changed: InspectTarget = { ...thread, permission: "gone" };
  assert.equal(stillOffered(changed, targets)?.permission, undefined);
});

test("a mode reads as the web page names it, by client first", async () => {
  const { permissionName } = await import("../src/inspect/permission-names.ts");
  const auto = { id: "auto", name: "Auto mode" };
  assert.equal(permissionName("en", "claude", auto), "Auto mode");
  assert.equal(
    permissionName("en", "codex", { id: "auto", name: "Auto" }),
    "Auto",
  );
  assert.equal(
    permissionName("en", "kimi", { id: "default", name: "Default" }),
    "Ask first",
  );
  assert.equal(
    permissionName("tr", "claude", { id: "plan", name: "Plan mode" }),
    "Plan mode",
  );
  assert.equal(permissionName("en", "x", { id: "new", name: "New" }), "New");
});
