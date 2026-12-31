import { test } from "node:test";
import assert from "node:assert/strict";
import {
  provider,
  quota,
  session,
  snapshotWith,
} from "@agent-hud/protocol/test-fixtures";
import type { Session } from "@agent-hud/protocol";
import {
  anyAgentWorking,
  configuredVendors,
  defaultHUDConfig,
  sessionWorking,
  type HUDConfig,
} from "../src/model.ts";
import { foldStyle, mayRest, type RestGate } from "../src/scene/rest.ts";

const idle: RestGate = {
  open: false,
  pointerInside: false,
  cardVisible: false,
  alert: false,
  working: false,
  ends: false,
  flying: false,
  dragging: false,
  guide: false,
  typing: false,
};

const gateFor = (sessions: readonly Pick<Session, "state">[]): RestGate => ({
  ...idle,
  working: anyAgentWorking(sessions),
});

test("only running and waiting sessions count as working", () => {
  const expected = {
    running: true,
    waiting: true,
    idle: false,
    unverified: false,
  } satisfies Record<Session["state"], boolean>;
  for (const state of Object.keys(expected) as (keyof typeof expected)[])
    assert.equal(sessionWorking({ state }), expected[state], state);
});

test("Simple + Auto-hide + logos rests while every agent is idle, and unfolds when one works", () => {
  const config: HUDConfig = {
    ...defaultHUDConfig,
    mode: "simple",
    autoHide: true,
    restStyle: "logos",
    separatesAgents: true,
  };
  assert.equal(foldStyle(config), "logos");
  const history = [
    session("idle-long", { state: "idle", tokens: 8_000_000 }),
    session("unknown", { state: "unverified", tokens: 2_000_000 }),
  ];
  assert.equal(mayRest(gateFor([])), true);
  assert.equal(mayRest(gateFor(history)), true);
  assert.equal(
    mayRest(gateFor([...history, session("live", { state: "running" })])),
    false,
  );
});

test("working keeps the dock unfolded without opening the panel gate", () => {
  const gate = gateFor([session("live", { state: "running" })]);
  assert.equal(gate.open, false);
  assert.equal(mayRest(gate), false);
});

test("an agent outside the dock's marks and current project still unfolds it", () => {
  const config: HUDConfig = {
    ...defaultHUDConfig,
    mode: "simple",
    autoHide: true,
    restStyle: "logos",
    separatesAgents: true,
    panelLayout: {
      hud: { agents: ["claude"] },
      sessions: { projects: ["~/current"] },
    },
  };
  const snapshot = snapshotWith({
    quotas: [quota({ id: "claude:weekly", vendor: "claude" })],
    providers: [
      provider("claude", { name: "Claude" }),
      provider("cursor", { name: "Cursor" }),
    ],
    sessions: [
      session("current-idle", {
        source: "claude",
        state: "idle",
        project: "~/current",
      }),
      session("outside-running", {
        source: "cursor",
        state: "running",
        project: "~/elsewhere",
        cwd: "/elsewhere",
      }),
    ],
  });
  assert.deepEqual(
    configuredVendors(snapshot, config).map((vendor) => vendor.key),
    ["claude"],
  );
  assert.equal(mayRest(gateFor(snapshot.sessions)), false);

  // Neither a mark nor a provider row: the session itself is in the snapshot.
  const unlisted = snapshotWith({
    sessions: [
      session("other-running", {
        source: "not-listed",
        state: "running",
        project: "~/elsewhere",
      }),
    ],
  });
  assert.deepEqual(configuredVendors(unlisted, config), []);
  assert.equal(mayRest(gateFor(unlisted.sessions)), false);
});

test("the dock waits for the last running or waiting session, not the first", () => {
  const first = session("first", { source: "claude", state: "running" });
  const second = session("second", { source: "codex", state: "running" });
  const waiting = session("waiting", { source: "cursor", state: "waiting" });
  assert.equal(mayRest(gateFor([first, second, waiting])), false);
  assert.equal(
    mayRest(gateFor([{ ...first, state: "idle" }, second, waiting])),
    false,
  );
  assert.equal(
    mayRest(
      gateFor([
        { ...first, state: "idle" },
        { ...second, state: "idle" },
        waiting,
      ]),
    ),
    false,
  );
  assert.equal(
    mayRest(
      gateFor([
        { ...first, state: "idle" },
        { ...second, state: "idle" },
        { ...waiting, state: "idle" },
      ]),
    ),
    true,
  );
});

test("historical idle sessions never count through tokens or a recent timestamp", () => {
  const snapshot = snapshotWith({
    sessions: [
      session("chatty-idle", {
        state: "idle",
        tokens: 50_000_000,
        updatedAt: new Date().toISOString(),
      }),
      session("unverified", {
        state: "unverified",
        tokens: 10_000_000,
        updatedAt: new Date().toISOString(),
      }),
    ],
  });
  assert.equal(anyAgentWorking(snapshot.sessions), false);
  assert.equal(mayRest(gateFor(snapshot.sessions)), true);
});
