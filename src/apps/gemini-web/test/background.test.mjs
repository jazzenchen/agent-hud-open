// The extension's worker against a stand-in browser: which tab gets what.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import * as actions from "../bridge/actions.mjs";

// The worker imports the bridge's rules as a module; here they are handed to it instead.
const source = readFileSync(
  new URL("../extension/background.js", import.meta.url),
  "utf8",
).replace(
  'import { fromCode } from "./actions.js";',
  "const { fromCode } = __actions;",
);
const clone = (message) => JSON.parse(JSON.stringify(message));

function load({ storage = {} } = {}) {
  const native = { sent: [] };
  const timers = [];
  let connect;
  const port = {
    postMessage: (message) => {
      if (native.broken)
        throw new Error("Attempting to use a disconnected port object");
      native.sent.push(clone(message));
    },
    onMessage: { addListener: (fn) => (native.say = fn) },
    onDisconnect: { addListener: (fn) => (native.gone = fn) },
    disconnect() {},
  };
  const chrome = {
    runtime: {
      connectNative: () => port,
      onConnect: { addListener: (fn) => (connect = fn) },
      lastError: null,
    },
    tabs: { update: () => Promise.resolve() },
    storage: {
      local: {
        get: async () => storage,
        set: async (values) => Object.assign(storage, values),
      },
    },
  };
  vm.runInNewContext(source, {
    chrome,
    __actions: actions,
    setTimeout: (fn) => timers.push(fn),
    clearTimeout() {},
    crypto: { randomUUID: () => "made-profile" },
  });
  const tab = (id) => {
    const sent = [];
    let say;
    let gone;
    connect({
      name: "gemini-web",
      sender: { tab: { id } },
      postMessage: (message) => sent.push(clone(message)),
      onMessage: { addListener: (fn) => (say = fn) },
      onDisconnect: { addListener: (fn) => (gone = fn) },
    });
    return { sent, say: (message) => say(message), close: () => gone() };
  };
  // The worker tries the bridge again on a timer of its own: run what waits on it now.
  const reconnect = () => {
    for (const fn of timers.splice(0)) fn();
  };
  // The worker reads its profile's id before it reaches the bridge: let what waits on that run.
  const settle = async () => {
    for (let i = 0; i < 5; i++) await new Promise(setImmediate);
  };
  return { native, tab, reconnect, settle, storage };
}

const holds = (session, ready) => ({
  type: "state",
  sessions: [{ id: session, ready }],
});

test("a message goes only to a tab whose conversation can take it now", async () => {
  const w = load();
  const ready = w.tab(1);
  await w.settle();
  ready.say(holds("c1", true));
  await new Promise((resolve) => setTimeout(resolve, 2));
  const busy = w.tab(2);
  busy.say(holds("c1", false));
  const deliver = {
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  };
  w.native.say(deliver);
  assert.deepEqual(ready.sent.at(-1), deliver);
  assert.equal(
    busy.sent.some((m) => m.type === "deliver"),
    false,
  );
  ready.say(holds("c1", false));
  w.native.say({ ...deliver, message: { id: "m-2", text: "y" } });
  assert.deepEqual(
    w.native.sent.at(-1),
    { type: "unrouted", session: "c1", message: "m-2" },
    "no page has it: the bridge keeps it for the next moment one can take it",
  );
});

test("a tab speaks only for the conversation it holds now", async () => {
  const w = load();
  const tab = w.tab(1);
  await w.settle();
  tab.say(holds("c2", true));
  const before = w.native.sent.length;
  tab.say({
    type: "call",
    rid: 7,
    session: "c1",
    action: { agent_hud: "list_sessions" },
  });
  assert.equal(w.native.sent.length, before, "nothing reaches the bridge");
  assert.equal(tab.sent.at(-1).ok, false);
  assert.equal(tab.sent.at(-1).rid, 7);
});

test("a held message, its end and a cancel reach every tab of their conversation, and only those", async () => {
  const w = load();
  const one = w.tab(1);
  const two = w.tab(2);
  const other = w.tab(3);
  await w.settle();
  one.say(holds("c1", true));
  two.say(holds("c1", false));
  other.say(holds("c2", true));
  for (const type of ["held", "unheld", "cancel"]) {
    const message = type === "held" ? { id: "m-1", text: "k" } : "m-1";
    w.native.say({ type, session: "c1", message });
    assert.equal(one.sent.at(-1).type, type);
    assert.equal(two.sent.at(-1).type, type, "busy or not");
    assert.notEqual(other.sent.at(-1).type, type);
  }
});

test("a tab that begins holding a conversation asks the bridge to show its held messages there", async () => {
  const w = load();
  const replays = () => w.native.sent.filter((m) => m.type === "replay");
  const one = w.tab(1);
  await w.settle();
  one.say(holds("c1", true));
  assert.deepEqual(
    replays().map((m) => m.sessions),
    [["c1"]],
  );
  one.say(holds("c1", false));
  assert.equal(replays().length, 1, "not again while it holds it");
  one.say(holds("c2", true));
  assert.deepEqual(replays().at(-1).sessions, ["c2"]);
  const two = w.tab(2);
  two.say(holds("c2", true));
  assert.equal(replays().length, 3, "a second tab of it shows them too");
  const state = w.native.sent.findLastIndex((m) => m.type === "state");
  const replay = w.native.sent.findLastIndex((m) => m.type === "replay");
  assert.ok(state < replay, "after the bridge knows the tab holds it");
});

test("a tab that goes mid-turn has its turn ended for it, and only the turn still running", async () => {
  const w = load();
  const one = w.tab(1);
  const two = w.tab(2);
  await w.settle();
  one.say(holds("c1", true));
  two.say(holds("c1", true));
  const turn = (id, phase, more) => ({
    type: "turn",
    session: "c1",
    phase,
    turn: id,
    ...more,
  });
  one.say(turn("t", "started", { delivered: "m-1" }));
  two.say(turn("u", "started"));
  two.say(turn("u", "completed"));
  one.close();
  two.close();
  const ended = w.native.sent.filter((m) => m.phase === "ended");
  assert.deepEqual(ended, [
    turn("t", "ended", { delivered: "m-1", reason: "aborted" }),
  ]);
});

test("what the tabs say of their turns while no bridge is connected reaches the next one", async () => {
  const w = load();
  const tab = w.tab(1);
  await w.settle();
  tab.say(holds("c1", true));
  w.native.gone(); // the bridge ended
  const turn = {
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  };
  tab.say(turn);
  const before = w.native.sent.length;
  w.reconnect();
  await w.settle();
  const after = w.native.sent.slice(before);
  assert.deepEqual(
    after.map((m) => m.type),
    ["hello", "state", "turn"],
  );
  assert.deepEqual(after.at(-1), turn);
});

test("an ask the bridge cannot be sent is answered at once", async () => {
  const w = load();
  const tab = w.tab(1);
  await w.settle();
  tab.say(holds("c1", true));
  w.native.broken = true;
  const action = { agent_hud: "list_sessions" };
  tab.say({ type: "call", rid: 9, session: "c1", action });
  assert.deepEqual([tab.sent.at(-1).rid, tab.sent.at(-1).ok], [9, false]);
});

test("hello says which Chrome profile this is, by an id kept in its storage", async () => {
  const fresh = load();
  fresh.tab(1);
  await fresh.settle();
  assert.equal(fresh.native.sent[0].profile, "made-profile");
  assert.equal(fresh.storage.profile, "made-profile");
  const kept = load({ storage: { profile: "kept-profile" } });
  kept.tab(1);
  await kept.settle();
  assert.equal(kept.native.sent[0].profile, "kept-profile");
});

test("the bridge's word that it serves this profile reaches every tab", async () => {
  const w = load();
  const one = w.tab(1);
  const two = w.tab(2);
  await w.settle();
  w.native.say({ type: "standby", standby: false });
  assert.equal(one.sent.at(-1).status.standby, false);
  assert.equal(two.sent.at(-1).status.standby, false);
});
