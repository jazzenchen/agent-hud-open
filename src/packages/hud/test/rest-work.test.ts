import { test } from "node:test";
import assert from "node:assert/strict";
import { session, snapshotWith } from "@agent-hud/protocol/test-fixtures";
import type { Session } from "@agent-hud/protocol";
import {
  keepDockVisible,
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

const gateFor = (sessions: readonly Session[]): RestGate => ({
  ...idle,
  working: keepDockVisible(sessions, {
    ...defaultHUDConfig,
    keepVisibleWhileWorking: true,
  }),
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

test("Auto-hide ignores work by default and ignores hidden projects even when opted in", () => {
  const live = session("hidden", {
    state: "running",
    project: "other",
    cwd: "shown",
  });
  const sessions = [session("idle", { state: "idle", project: "shown" }), live];
  const config = {
    ...defaultHUDConfig,
    autoHide: true,
    panelLayout: { sessions: { projects: ["shown"] } },
  };
  const rests = (rows: Session[], enabled = config.keepVisibleWhileWorking) =>
    mayRest({
      ...idle,
      working: keepDockVisible(rows, {
        ...config,
        keepVisibleWhileWorking: enabled,
      }),
    });
  const shown = { ...live, project: "shown" };
  assert.equal(rests([shown]), true);
  assert.equal(rests(sessions, true), true);
  assert.equal(rests([...sessions, shown], true), false);
  assert.equal(rests([{ ...live, project: null }], true), false);
  assert.equal(rests([{ ...live, state: "waiting" }], true), true);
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
  assert.equal(
    keepDockVisible(snapshot.sessions, {
      ...defaultHUDConfig,
      keepVisibleWhileWorking: true,
    }),
    false,
  );
  assert.equal(mayRest(gateFor(snapshot.sessions)), true);
});
