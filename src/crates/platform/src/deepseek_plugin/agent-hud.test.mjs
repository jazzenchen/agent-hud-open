// The DeepSeek Harness plugin against a stand-in for Harness's ctx: what it
// writes in the channel folder, what it submits, and how it races the client's
// own question and approval cards.
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

// Join the plugin modules in the order of `SCRIPT` in mod.rs.
const joined = fs.mkdtempSync(path.join(os.tmpdir(), "dsh-plugin-module-"));
fs.writeFileSync(
  path.join(joined, "agent-hud.mjs"),
  ["agent-hud.mjs", "agent-hud-inbox.mjs", "agent-hud-starts.mjs", "agent-hud-steer.mjs", "agent-hud-queue.mjs", "agent-hud-archive.mjs", "agent-hud-tools.mjs"]
    .map((name) => fs.readFileSync(new URL(name, import.meta.url), "utf8"))
    .join(""),
);
const { start, apply } = await import(pathToFileURL(path.join(joined, "agent-hud.mjs")).href);
test.after(() => fs.rmSync(joined, { recursive: true, force: true }));

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(check, ms = 2000, interval = 5) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const value = check();
    if (value) return value;
    await wait(interval);
  }
  throw new Error("timed out");
}

// Opt in with the installed package's lib/bin.js. Never use a running
// Harness host or its home, configuration, credentials or environment.
const harnessCli = process.env.AGENTHUD_TEST_DSH;
if (harnessCli) test("installed Harness groups a new session and resumes it once", async () => {
  const { spawn } = await import("node:child_process");
  const { createRequire } = await import("node:module");
  const cli = path.resolve(harnessCli);
  const llm = pathToFileURL(createRequire(cli).resolve("@deepseek-ai/dsh-llm")).href;
  const home = path.join(joined, "fixture home");
  const dsh = path.join(home, ".dsh");
  const cwd = path.join(home, "work");
  const result = path.join(home, "result.json");
  for (const dir of [cwd, dsh, path.join(home, "secondary")]) fs.mkdirSync(dir, { recursive: true });
  const probe = path.join(joined, "harness-fixture.mjs");
  fs.copyFileSync(new URL("./harness-fixture.mjs", import.meta.url), probe);
  fs.writeFileSync(path.join(dsh, "cordis.patch.yml"), JSON.stringify([
    { insert: [{ id: "hud-harness-test", name: probe, config: { result, llm } }] },
  ]));
  const env = {
    HOME: home, USERPROFILE: home, DSH_HOME: dsh,
    APPDATA: path.join(home, "Roaming"), LOCALAPPDATA: path.join(home, "Local"),
    TMPDIR: home, TMP: home, TEMP: home,
    PATH: [path.dirname(process.execPath), "/usr/bin", "/bin"].join(path.delimiter),
  };
  if (process.env.SystemRoot) {
    env.SystemRoot = process.env.SystemRoot;
    env.PATH = [path.dirname(process.execPath), path.join(env.SystemRoot, "System32")].join(path.delimiter);
  }
  const child = spawn(process.execPath, [
    cli, "web", "--no-open", "--host", "127.0.0.1", "--port", "0",
  ], { cwd, env, stdio: "ignore", windowsHide: true });
  const exited = new Promise((resolve) => child.once("close", resolve));
  let failed;
  child.once("error", (error) => { failed = error; });
  try {
    const answer = await until(() => {
      if (failed) throw failed;
      const status = child.exitCode ?? child.signalCode;
      assert.equal(status, null, `Harness exited before the fixture finished (${status})`);
      return fs.existsSync(result) && JSON.parse(fs.readFileSync(result, "utf8"));
    }, 45_000, 50);
    if (answer.error) assert.fail(answer.error);
    assert.equal(answer.passed, true);
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGINT");
    const timeout = setTimeout(() => child.kill("SIGKILL"), 5_000);
    await exited.finally(() => clearTimeout(timeout));
  }
});

/** Harness's ctx as far as the plugin uses it. */
function harness() {
  const listeners = new Map();
  const agents = new Map();
  const effects = [];
  const ctx = {
    controller: undefined,
    /** Other services by name: the loader, tools and the like. */
    services: {},
    on(name, fn, options) {
      const list = listeners.get(name) ?? [];
      if (options?.prepend) list.unshift(fn);
      else list.push(fn);
      listeners.set(name, list);
      return () => list.splice(list.indexOf(fn), 1);
    },
    effect(fn) {
      effects.push(fn());
    },
    get(key) {
      if (key in ctx.services) return ctx.services[key];
      if (key === "sessionController") return ctx.controller;
      if (key === "agentDefaultModel") return ctx.defaults;
      return key === "workspaceRegistry" ? ctx.workspaces : undefined;
    },
    agents: {
      list: () => [...agents.values()],
      get: (id) => agents.get(id),
    },
  };
  return {
    ctx,
    agents,
    effects,
    /** A waterfall whose last answerer is `last`. */
    waterfall(name, input, last) {
      const list = listeners.get(name) ?? [];
      const step = (index) =>
        index < list.length
          ? Promise.resolve(list[index](input, () => step(index + 1)))
          : Promise.resolve().then(last);
      return step(0);
    },
    emit(name, ...args) {
      for (const fn of listeners.get(name) ?? []) fn(...args);
    },
  };
}

function setup(t, options = {}, services = {}) {
  const channel = fs.mkdtempSync(path.join(os.tmpdir(), "dsh-plugin-"));
  const h = harness();
  Object.assign(h.ctx.services, services);
  const plugin = start(h.ctx, channel, {
    host: 4242,
    checkInMs: 60_000,
    promptPollMs: 60_000,
    answerPollMs: 5,
    ...options,
  });
  t.after(() => {
    plugin.stop();
    fs.rmSync(channel, { recursive: true, force: true });
  });
  const json = (...parts) => JSON.parse(fs.readFileSync(path.join(channel, ...parts), "utf8"));
  const files = (...parts) => {
    try {
      return fs.readdirSync(path.join(channel, ...parts));
    } catch {
      return [];
    }
  };
  return { channel, h, plugin, json, files };
}

const session = "session-11111111-2222-4333-8444-555555555555";

test("apply needs an absolute channel and runs nothing without one", () => {
  const h = harness();
  apply(h.ctx, {});
  apply(h.ctx, { channel: "relative/folder" });
  assert.equal(h.effects.length, 0);
});

test("open sessions check in, subagents do not, and ended sessions say so", (t) => {
  const { h, plugin, json, files } = setup(t);
  h.agents.set(session, { id: session });
  h.agents.set("session-child", { id: "session-child", parent: { id: session } });
  plugin.tick();
  assert.deepEqual(files("sessions"), [`${session}.json`]);
  const checkIn = json("sessions", `${session}.json`);
  assert.equal(checkIn.host, 4242);
  assert.equal(checkIn.channelVersion, 8);
  assert.equal(typeof checkIn.at, "number");
  h.agents.delete(session);
  plugin.tick();
  assert.equal(typeof json("sessions", `${session}.json`).ended, "number");
});

test("a new session checks in at once, and a disposed one ends", (t) => {
  const { h, json } = setup(t);
  const agent = { id: session };
  h.emit("agent/created", { agent, source: "startup" });
  assert.equal(typeof json("sessions", `${session}.json`).at, "number");
  h.emit("agent/disposed", { agent });
  assert.equal(typeof json("sessions", `${session}.json`).ended, "number");
});

test("words left for a session are queued through the session controller", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session });
  const sent = [];
  h.ctx.controller = {
    prompt: async (input, signal) => {
      assert.ok(signal instanceof AbortSignal);
      sent.push(input);
      return { accepted: true };
    },
  };
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const later = "ffffffff-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  fs.writeFileSync(path.join(dir, `${later}.json`), JSON.stringify({ id: later, text: "second", at: 2, expiresAt: Date.now() + 60_000 }));
  fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, text: "first", at: 1, expiresAt: Date.now() + 60_000 }));
  plugin.tick();
  await until(() => json("prompts", session, `${later}.json`).startedAt);
  assert.deepEqual(
    sent.map(({ requestId, sessionId, mode, content }) => [requestId, sessionId, mode, content[0].text]),
    [
      [id, session, "queue", "first"],
      [later, session, "queue", "second"],
    ],
  );
  assert.equal(typeof json("prompts", session, `${id}.json`).takenAt, "number");
  plugin.tick();
  assert.equal(sent.length, 2, "a taken prompt is never submitted again");
});

test("Harness gets messages within a millisecond in order, including older files", async (t) => {
  const { h, plugin, channel } = setup(t);
  h.agents.set(session, { id: session });
  const sent = [];
  h.ctx.controller = {
    prompt: async ({ requestId }) => {
      sent.push(requestId);
      return { accepted: true };
    },
  };
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  for (const [id, at, subMsNanos] of [["old", 1], ["z", 2, 100_000], ["a", 2, 200_000]]) {
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, text: id, at, subMsNanos }));
  }
  plugin.tick();
  await until(() => sent.length === 3);
  assert.deepEqual(sent, ["old", "z", "a"]);
});

test("words behind a turn wait in Harness's queue, start when a turn takes them, and can be withdrawn there", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const inbox = { nextTurn: [], nextStep: [] };
  h.agents.set(session, { id: session, inbox });
  const removed = [];
  let lost = false;
  h.ctx.controller = {
    prompt: async (input) => {
      inbox.nextTurn.push({ id: `item-${input.requestId}`, source: { kind: "user", rpcId: input.requestId } });
      return { accepted: true };
    },
    updateQueue: async ({ sessionId, itemId, action }) => {
      assert.equal(sessionId, session);
      assert.deepEqual(action, { kind: "remove" });
      if (lost) throw Object.assign(new Error("queued item is no longer pending"), { code: "session/queue-item-not-found" });
      removed.push(itemId);
      inbox.nextTurn = inbox.nextTurn.filter((item) => item.id !== itemId);
      return { accepted: true };
    },
  };
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  const put = (id) =>
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, text: id, at: 1, expiresAt: Date.now() + 60_000 }));
  for (const id of ["p-runs", "p-withdrawn", "p-crossed"]) put(id);
  plugin.tick();
  await until(() => json("prompts", session, "p-crossed.json").queuedAt);
  for (const id of ["p-runs", "p-withdrawn", "p-crossed"]) {
    const file = json("prompts", session, `${id}.json`);
    assert.equal(file.itemId, `item-${id}`);
    assert.equal(file.startedAt, undefined, "queued is not started");
    assert.equal(typeof file.takenAt, "number");
  }
  // A turn takes the first; the person withdraws the second.
  inbox.nextTurn = inbox.nextTurn.filter((item) => item.id !== "item-p-runs");
  fs.writeFileSync(path.join(dir, "p-withdrawn.cancel"), "{}");
  plugin.tick();
  await until(() => json("prompts", session, "p-withdrawn.json").cancelledAt);
  assert.equal(typeof json("prompts", session, "p-runs.json").startedAt, "number");
  assert.deepEqual(removed, ["item-p-withdrawn"]);
  assert.equal(json("prompts", session, "p-withdrawn.json").startedAt, undefined);
  // A withdrawal that crosses the turn taking it: Harness refuses, and it started.
  lost = true;
  fs.writeFileSync(path.join(dir, "p-crossed.cancel"), "{}");
  plugin.tick();
  await until(() => json("prompts", session, "p-crossed.json").startedAt);
  assert.equal(json("prompts", session, "p-crossed.json").cancelledAt, undefined);
});

test("words a turn takes at once, or on a Harness with no inbox to read, start as before", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, inbox: { nextTurn: [], nextStep: [] } });
  h.ctx.controller = { prompt: async () => ({ accepted: true }) };
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "p-idle.json"), JSON.stringify({ id: "p-idle", text: "x", at: 1, expiresAt: Date.now() + 60_000 }));
  plugin.tick();
  await until(() => json("prompts", session, "p-idle.json").startedAt);
  assert.equal(json("prompts", session, "p-idle.json").queuedAt, undefined);
});

/** Leaves a steer for `session`, as the app does (`leave_steer`). */
function leaveSteer(channel, id, text, turn) {
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(
    path.join(dir, `${id}.json`),
    JSON.stringify({ id, text, at: 1, expiresAt: Date.now() + 8_000, asUser: false, mode: "steer", turn }),
  );
}

test("a delayed steer cannot enter a replacement Harness turn", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  let sent = 0;
  h.ctx.controller = { prompt: async () => { sent++; } };
  h.agents.set(session, { id: session, status: "running", phase: { turn: 8 } });
  leaveSteer(channel, "old", "old", "7");
  leaveSteer(channel, "race", "race", "8");
  plugin.tick();
  assert.equal(json("sessions", session + ".json").turn, "8");
  h.agents.set(session, { id: session, status: "running", phase: { turn: 9 } });
  await until(() => json("prompts", session, "race.json").refused);
  assert.match(json("prompts", session, "old.json").refused, /changed/);
  assert.equal(sent, 0);
  h.agents.set(session, { id: session, status: "idle" });
  plugin.tick();
  assert.equal(json("sessions", session + ".json").turn, null);
});

test("a steer goes into the turn in progress and names it", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const agent = { id: session, status: "running", phase: { kind: "running", turn: 7 } };
  h.agents.set(session, agent);
  const sent = [];
  h.ctx.controller = {
    prompt: async (input) => {
      sent.push(input);
      return { accepted: true };
    },
  };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000001";
  leaveSteer(channel, id, "Stop: the API is v2 now.");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).startedAt && json("prompts", session, `${id}.json`));
  assert.equal(done.steeredInto, "7");
  assert.deepEqual(
    sent.map(({ requestId, sessionId, mode, content }) => [requestId, sessionId, mode, content[0].text]),
    [[id, session, "steer", "Stop: the API is v2 now."]],
  );
});

test("a steer with no turn in progress is refused and never queued instead", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "idle", phase: { kind: "idle", lastTurn: 7 } });
  const sent = [];
  h.ctx.controller = { prompt: async (input) => (sent.push(input), { accepted: true }) };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000002";
  leaveSteer(channel, id, "Stop.");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.equal(done.refused, "No turn is in progress to steer");
  assert.equal(sent.length, 0, "Harness is never asked: its steer would start a turn");
});

test("a steer to a session that waits on a question is refused", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "running", phase: { kind: "running", turn: 3 } });
  const sent = [];
  h.ctx.controller = { prompt: async (input) => (sent.push(input), { accepted: true }) };
  const request = question(new AbortController().signal);
  h.waterfall("user-questions/request", request, () => new Promise(() => {}));
  await until(() => fs.readdirSync(path.join(channel, "asks")).length > 0);
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000003";
  leaveSteer(channel, id, "Stop.");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.match(done.refused, /approval or a question/);
  assert.equal(sent.length, 0);
});

test("a steer to a host with no session controller is refused at once", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "running", phase: { kind: "running", turn: 2 } });
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000005";
  leaveSteer(channel, id, "Stop.");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.match(done.refused, /takes no messages/);
});

test("a steer whose turn ended while Harness took it names no turn", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const agent = { id: session, status: "running", phase: { kind: "running", turn: 4 } };
  h.agents.set(session, agent);
  h.ctx.controller = {
    prompt: async () => {
      agent.status = "running";
      agent.phase = { kind: "running", turn: 5 };
      return { accepted: true };
    },
  };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000004";
  leaveSteer(channel, id, "Stop.");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).startedAt && json("prompts", session, `${id}.json`));
  assert.equal(done.steeredInto, undefined, "it may have started a turn of its own");
});

/** Leaves a stop for `session`, as the app does (`leave_stop`). */
function leaveStop(channel, id, turn) {
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(
    path.join(dir, `${id}.json`),
    JSON.stringify({
      id, text: "", at: 1, expiresAt: Date.now() + 8_000, asUser: false, mode: "stop",
      ...(turn === undefined ? {} : { turn }),
    }),
  );
}

test("a stop that names the turn in progress ends it; one naming an ended turn is refused", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "running", phase: { kind: "running", turn: 4 } });
  const cancelled = [];
  h.ctx.controller = { cancel: (request) => (cancelled.push(request), { accepted: true }) };
  const old = "aaaaaaaa-bbbb-4ccc-8ddd-000000000040";
  leaveStop(channel, old, "3");
  plugin.tick();
  const refused = await until(() => json("prompts", session, `${old}.json`).refused && json("prompts", session, `${old}.json`));
  assert.match(refused.refused, /Turn 3 has ended; turn 4 is in progress/);
  assert.equal(cancelled.length, 0, "a turn the sender did not see is never stopped");
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000041";
  leaveStop(channel, id, "4");
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).stoppedAt && json("prompts", session, `${id}.json`));
  assert.equal(done.stopped, "4");
  assert.deepEqual(cancelled, [{ sessionId: session }]);
});

test("a stop ends the turn in progress through the controller and names it", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "running", phase: { kind: "running", turn: 9 } });
  const cancelled = [];
  const sent = [];
  h.ctx.controller = {
    cancel: (request) => (cancelled.push(request), { accepted: true }),
    prompt: async (input) => (sent.push(input), { accepted: true }),
  };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000011";
  leaveStop(channel, id);
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).stoppedAt && json("prompts", session, `${id}.json`));
  assert.equal(done.stopped, "9");
  assert.deepEqual(cancelled, [{ sessionId: session }]);
  assert.equal(sent.length, 0, "a stop sends no words");
  plugin.tick();
  assert.equal(cancelled.length, 1, "a taken stop is never asked again");
});

test("a stop with no turn in progress is refused and Harness is not asked", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "idle", phase: { kind: "idle", lastTurn: 9 } });
  const cancelled = [];
  h.ctx.controller = { cancel: (request) => (cancelled.push(request), { accepted: true }) };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000012";
  leaveStop(channel, id);
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.equal(done.refused, "No turn is in progress to stop");
  assert.equal(cancelled.length, 0);
});

test("a stop goes to a session that waits on a question, and Harness's refusal is written", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "waiting" });
  h.ctx.controller = {
    cancel: () => {
      throw new Error('session "x" not found (not attached)');
    },
  };
  const request = question(new AbortController().signal);
  h.waterfall("user-questions/request", request, () => new Promise(() => {}));
  await until(() => fs.readdirSync(path.join(channel, "asks")).length > 0);
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000013";
  leaveStop(channel, id);
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.match(done.refused, /not attached/);
});

test("a stop to a host with no cancel is refused at once", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session, status: "running", phase: { kind: "running", turn: 2 } });
  h.ctx.controller = { prompt: async () => ({ accepted: true }) };
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000014";
  leaveStop(channel, id);
  plugin.tick();
  const done = await until(() => json("prompts", session, `${id}.json`).refused && json("prompts", session, `${id}.json`));
  assert.match(done.refused, /cannot stop a turn/);
});

test("on a Harness whose agents have no model.select, a start chooses through selectModel and puts the default back", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const calls = [];
  let current = { provider: "deepseek-official", model: "deepseek-flash", reasoningEffort: "high" };
  h.ctx.defaults = {
    currentSelection: () => current,
    saveSelection: async (selection) => {
      calls.push(["default", selection.model, selection.reasoningEffort]);
      current = selection;
    },
  };
  const made = "session-0000000a-2222-4333-8444-555555555555";
  h.ctx.controller = {
    // Harness 0.2.1: the agent resolves, with no model.select on it.
    resolveAgent: async () => ({ agent: { id: made } }),
    modelCatalog: async () => ({
      default: current,
      groups: [{ id: "deepseek-official", name: "DeepSeek", models: [{ id: "deepseek-pro", name: "Pro", reasoning: { efforts: [{ id: "low", name: "Low" }] } }] }],
    }),
    selectModel: async (request) => {
      calls.push(["select", request.sessionId, request.model, request.reasoningEffort]);
      current = { provider: request.provider, model: request.model, reasoningEffort: request.reasoningEffort };
      return { selected: current };
    },
    create: async () => (calls.push(["create"]), { sessionId: made }),
    prompt: async (input) => (calls.push(["prompt", input.sessionId]), { accepted: true }),
  };
  const starts = path.join(channel, "starts", "4242");
  fs.mkdirSync(starts, { recursive: true });
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000021";
  fs.writeFileSync(path.join(starts, `${id}.json`), JSON.stringify({ id, cwd: path.join(channel, "work"), text: "hi", at: 1, expiresAt: Date.now() + 60_000, model: { provider: "deepseek-official", model: "deepseek-pro", reasoningEffort: "low" } }));
  plugin.tick();
  const done = await until(() => json("starts", "4242", `${id}.json`).startedAt && json("starts", "4242", `${id}.json`));
  assert.equal(done.sessionId, made);
  assert.deepEqual(calls, [
    ["create"],
    ["select", made, "deepseek-pro", "low"],
    ["default", "deepseek-flash", "high"],
    ["prompt", made],
  ]);
  assert.deepEqual(current, { provider: "deepseek-official", model: "deepseek-flash", reasoningEffort: "high" });
});

test("a start that names a model on a Harness with no selector is refused before any session is made", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  let created = 0;
  h.ctx.controller = {
    modelCatalog: async () => ({ groups: [{ id: "p", models: [{ id: "m" }] }] }),
    create: async () => (created++, { sessionId: session }),
    prompt: async () => ({ accepted: true }),
  };
  h.ctx.agents = undefined;
  const starts = path.join(channel, "starts", "4242");
  fs.mkdirSync(starts, { recursive: true });
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-000000000022";
  fs.writeFileSync(path.join(starts, `${id}.json`), JSON.stringify({ id, cwd: path.join(channel, "work"), text: "hi", at: 1, expiresAt: Date.now() + 60_000, model: { provider: "p", model: "m" } }));
  plugin.tick();
  assert.match(await until(() => json("starts", "4242", `${id}.json`).refused), /no session-only model selector/);
  assert.equal(created, 0);
});

test("Harness 0.4 lists and rechecks models through modelController before creating a session", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const choice = { provider: "offline", model: "small" };
  const model = { id: choice.model, name: "Small" };
  const offer = { default: choice, groups: [{ id: choice.provider, name: "Local", models: [model] }] };
  const calls = [];
  h.ctx.services.modelController = {
    catalog: async () => offer,
  };
  h.ctx.controller = {
    create: async () => (calls.push("create"), { sessionId: session }),
    resolveAgent: async () => ({ agent: { model: { select: (value) => calls.push(value) } } }),
    prompt: async () => (calls.push("prompt"), { accepted: true }),
  };
  const dir = path.join(channel, "starts", "4242");
  fs.mkdirSync(dir, { recursive: true });
  const ask = async (id) => {
    fs.writeFileSync(path.join(dir, id + ".json"), JSON.stringify({ id, cwd: channel, text: "hi", model: choice }));
    plugin.tick();
    return until(() => {
      const reply = json("starts", "4242", id + ".json");
      return (reply.startedAt || reply.refused) && reply;
    });
  };
  assert.equal((await ask("valid")).sessionId, session);
  assert.deepEqual(calls.splice(0), ["create", choice, "prompt"]);
  plugin.tick();
  assert.deepEqual(json("hosts", "4242.json").models, offer);

  // The periodic check-in still has the old listing. The start must use
  // the live catalog even when an older API is also present.
  h.ctx.controller.modelCatalog = async () => offer;
  h.ctx.services.modelController.catalog = async () => ({ groups: [] });
  assert.match((await ask("withdrawn")).refused, /does not offer offline\/small/);
  h.ctx.services.modelController.catalog = async () => { throw new Error("catalog unavailable"); };
  assert.match((await ask("offline")).refused, /catalog unavailable/);
  assert.deepEqual(calls, []);
});

test("a named start uses a session-only model and effort; the host lists available efforts", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session });
  const calls = [];
  let current = { provider: "deepseek-official", model: "deepseek-flash", reasoningEffort: "high" };
  h.ctx.defaults = {
    currentSelection: () => current,
    saveSelection: async (selection) => {
      calls.push(["default", selection.model]);
      current = selection;
    },
  };
  h.ctx.controller = {
    resolveAgent: async (id) => ({ agent: { model: { select: (choice) => calls.push(["session-only", id, choice]) } } }),
    modelCatalog: async () => ({
      default: current,
      groups: [{ id: "deepseek-official", name: "DeepSeek", models: [{ id: "deepseek-flash", name: "Flash", reasoning: {} }, { id: "deepseek-pro", name: "Pro", reasoning: { efforts: [{ id: "low", name: "Low" }], defaultEffort: "low" } }] }],
    }),
    // Harness saves a session's choice as the default for new sessions too.
    selectModel: async (request) => {
      calls.push(["select", request.sessionId, request.model]);
      current = { provider: request.provider, model: request.model };
      return { selected: current };
    },
    create: async () => ({ sessionId: "session-00000009-2222-4333-8444-555555555555" }),
    prompt: async (input) => {
      calls.push(["prompt", input.sessionId]);
      return { accepted: true };
    },
  };
  const pro = { provider: "deepseek-official", model: "deepseek-pro" };
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  const id = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, text: "in pro", at: 1, expiresAt: Date.now() + 60_000, model: pro }));
  plugin.tick();
  await until(() => json("prompts", session, `${id}.json`).startedAt);
  assert.deepEqual(calls.splice(0), [["select", session, "deepseek-pro"], ["default", "deepseek-flash"], ["prompt", session]]);
  assert.deepEqual(current, { provider: "deepseek-official", model: "deepseek-flash", reasoningEffort: "high" });

  const starts = path.join(channel, "starts", "4242");
  fs.mkdirSync(starts, { recursive: true });
  fs.writeFileSync(path.join(starts, `${id}.json`), JSON.stringify({ id, cwd: path.join(channel, "work"), text: "hi", at: 1, expiresAt: Date.now() + 60_000, model: { ...pro, reasoningEffort: "low" } }));
  plugin.tick();
  await until(() => json("starts", "4242", `${id}.json`).startedAt);
  const made = "session-00000009-2222-4333-8444-555555555555";
  assert.deepEqual(calls.splice(0), [["session-only", made, { ...pro, reasoningEffort: "low" }], ["prompt", made]]);
  assert.equal(current.reasoningEffort, "high");
  const invalid = "unsupported-effort";
  fs.writeFileSync(path.join(starts, `${invalid}.json`), JSON.stringify({
    id: invalid, cwd: path.join(channel, "work"), text: "hi",
    model: { ...pro, reasoningEffort: "high" },
  }));
  plugin.tick();
  assert.match(await until(() => json("starts", "4242", `${invalid}.json`).refused), /does not offer effort high/);
  assert.equal(json("starts", "4242", `${invalid}.json`).sessionId, undefined);
  assert.deepEqual(calls.splice(0), []);


  const listed = await until(() => {
    plugin.tick();
    return json("hosts", "4242.json").models;
  });
  assert.equal(json("hosts", "4242.json").channelVersion, 8);
  assert.deepEqual(listed, {
    default: { provider: "deepseek-official", model: "deepseek-flash", reasoningEffort: "high" },
    groups: [{ id: "deepseek-official", name: "DeepSeek", models: [
      { id: "deepseek-flash", name: "Flash" },
      { id: "deepseek-pro", name: "Pro", reasoning: { efforts: [{ id: "low", name: "Low" }], defaultEffort: "low" } },
    ] }],
  });
});

test("the host checks in, and says it is gone when it stops", (t) => {
  const { plugin, json, files } = setup(t);
  const checkIn = json("hosts", "4242.json");
  assert.equal(typeof checkIn.at, "number");
  assert.equal(checkIn.desktop, false);
  plugin.stop();
  assert.deepEqual(files("hosts"), []);
});

test("a start makes a session in the folder's workspace and queues its first message", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const made = [];
  const sent = [];
  const knownFolder = path.join(channel, "斗蛐蛐2");
  const otherFolder = path.join(channel, "other");
  h.ctx.workspaces = { list: () => [{ id: "ws-1", path: knownFolder }] };
  h.ctx.controller = {
    create: async (request) => {
      made.push(request);
      return { sessionId: `session-0000000${made.length}-2222-4333-8444-555555555555` };
    },
    prompt: async (input, signal) => {
      assert.ok(signal instanceof AbortSignal);
      sent.push(input);
      return { accepted: true };
    },
  };
  const dir = path.join(channel, "starts", "4242");
  fs.mkdirSync(dir, { recursive: true });
  const known = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const other = "bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  const ask = (id, cwd) =>
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, cwd, text: `hello ${id}`, at: 1, expiresAt: Date.now() + 60_000 }));
  // The HUD can join the last path component with a forward slash on Windows.
  ask(known, `${path.dirname(knownFolder)}/${path.basename(knownFolder)}`);
  plugin.tick();
  await until(() => json("starts", "4242", `${known}.json`).startedAt);
  ask(other, otherFolder);
  plugin.tick();
  await until(() => json("starts", "4242", `${other}.json`).startedAt);
  assert.deepEqual(made, [{ workspaceId: "ws-1" }, { cwd: otherFolder }]);
  const first = json("starts", "4242", `${known}.json`);
  assert.equal(first.sessionId, "session-00000001-2222-4333-8444-555555555555");
  assert.deepEqual(
    sent.map(({ requestId, sessionId, mode, content }) => [requestId, sessionId, mode, content[0].text]),
    [
      [known, first.sessionId, "queue", `hello ${known}`],
      [other, "session-00000002-2222-4333-8444-555555555555", "queue", `hello ${other}`],
    ],
  );
  plugin.tick();
  assert.equal(made.length, 2, "a taken start never makes a second session");
});

test("Harness 0.4 keeps a workspace's folder in its default environment", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const made = [];
  h.ctx.controller = {
    create: async (request) => (made.push(request), { sessionId: `session-new-${made.length}` }),
    prompt: async () => ({ accepted: true }),
  };
  const knownFolder = path.join(channel, "project");
  const extraFolder = path.join(channel, "extra");
  const directories = { "env-2": [knownFolder, extraFolder] };
  h.ctx.workspaces = {
    // The first names an environment the registry has no record of.
    list: () => [
      { id: "ws-1", defaultEnvironmentId: "env-gone" },
      { id: "ws-2", defaultEnvironmentId: "env-2" },
    ],
    environments: {
      mainDirectory: (id) => {
        if (!directories[id]) throw new Error("ENVIRONMENT_UNKNOWN");
        return directories[id][0];
      },
    },
  };
  const dir = path.join(channel, "starts", "4242");
  fs.mkdirSync(dir, { recursive: true });
  const ask = async (id, cwd) => {
    const request = { id, cwd, text: "go", expiresAt: Date.now() + 60_000 };
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify(request));
    plugin.tick();
    await until(() => json("starts", "4242", `${id}.json`).startedAt);
  };

  await ask("1-1-0", knownFolder + path.sep);
  // A second folder of a workspace is not where its sessions start.
  await ask("1-1-1", extraFolder);
  assert.deepEqual(made, [{ workspaceId: "ws-2" }, { cwd: extraFolder }]);
});

test("a start follows a folder alias only to an unambiguous Harness workspace", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const starts = path.join(channel, "starts", "4242");
  fs.mkdirSync(starts, { recursive: true });
  const made = [];
  h.ctx.controller = {
    create: async (input) => (made.push(input), { sessionId: `session-${made.length}` }),
    prompt: async () => ({ accepted: true }),
  };
  const ask = async (id, cwd) => {
    fs.writeFileSync(path.join(starts, id + ".json"), JSON.stringify({ id, cwd, text: "go" }));
    plugin.tick();
    plugin.tick();
    await until(() => json("starts", "4242", id + ".json").startedAt);
  };
  const main = path.join(channel, "project");
  const link = path.join(channel, "shortcut");
  const workspace = { id: "one", path: main };
  const second = { id: "two", path: main };
  // Before 0.4 each physical directory had at most one workspace.
  const registry = {
    list: () => [workspace],
    resolveByPath: async (cwd) => cwd === link ? workspace : undefined,
  };
  h.ctx.workspaces = registry;
  await ask("legacy", link);
  registry.findByMainDirectory = async (cwd) => cwd === link ? [workspace] : [];
  await ask("current", link);
  // Never fall back to the single-result lookup for a shared main directory.
  registry.findByMainDirectory = async () => [workspace, second];
  await ask("shared", link);
  registry.list = () => [workspace, second];
  await ask("same", main);
  registry.findByMainDirectory = async () => { throw new Error("directory unavailable"); };
  await ask("gone", link);
  assert.deepEqual(made, [
    { workspaceId: "one" }, { workspaceId: "one" },
    { cwd: link }, { cwd: main }, { cwd: link },
  ]);
});

test("remote projects register once at the exact Harness root and never adopt a parent", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const dir = path.join(channel, "starts", "4242");
  const parent = path.join(channel, "old");
  const child = path.join(parent, "新项目");
  const other = path.join(parent, "other");
  for (const folder of [dir, child, other]) fs.mkdirSync(folder, { recursive: true });
  const entries = [{ id: "parent", path: parent }];
  const made = [], registered = [];
  h.ctx.controller = {
    create: async (request) => (made.push(request), { sessionId: "session-" + made.length }),
    prompt: async () => ({ accepted: true }),
  };
  h.ctx.workspaces = {
    list: () => entries,
    resolveByPath: async () => undefined,
    create: async (folder, name) => {
      registered.push([folder, name]);
      const workspace = { id: "new", path: folder };
      entries.push(workspace);
      return workspace;
    },
  };
  const ask = async (id, cwd, registerWorkspace) => {
    const file = id + ".json";
    fs.writeFileSync(path.join(dir, file), JSON.stringify({ id, cwd, text: "go", registerWorkspace }));
    plugin.tick();
    return until(() => {
      const reply = json("starts", "4242", file);
      return reply.startedAt || reply.refused ? reply : undefined;
    });
  };
  await ask("local", child, false);
  await ask("remote", child, true);
  await ask("again", child, true);
  h.ctx.workspaces.resolveByPath = async () => entries[0];
  assert.match((await ask("wrong", other, true)).refused, /different workspace/);
  assert.deepEqual(registered, [[child, "新项目"]]);
  assert.deepEqual(made, [{ cwd: child }, { workspaceId: "new" }, { workspaceId: "new" }]);
});

test("a start waits for the controller, and refusals and expiry are written", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  const dir = path.join(channel, "starts", "4242");
  fs.mkdirSync(dir, { recursive: true });
  const ask = (id, more = {}) =>
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, cwd: path.join(channel, "work"), text: "hi", at: 1, expiresAt: Date.now() + 60_000, ...more }));
  ask("waits");
  ask("relative", { cwd: "work" });
  plugin.tick();
  assert.equal(json("starts", "4242", "waits.json").takenAt, undefined);
  ask("expired", { expiresAt: 1 });
  let refuse = "create";
  h.ctx.controller = {
    create: async () => {
      if (refuse === "create") throw new Error("no such folder");
      return { sessionId: session };
    },
    prompt: async () => ({ accepted: false, reason: "busy" }),
  };
  plugin.tick();
  await until(() => json("starts", "4242", "waits.json").refused);
  assert.equal(json("starts", "4242", "waits.json").refused, "no such folder");
  assert.equal(json("starts", "4242", "waits.json").sessionId, undefined);
  assert.equal(typeof json("starts", "4242", "expired.json").expiredAt, "number");
  assert.equal(json("starts", "4242", "relative.json").takenAt, undefined);
  refuse = "prompt";
  ask("made");
  plugin.tick();
  await until(() => json("starts", "4242", "made.json").refused);
  assert.deepEqual(
    [json("starts", "4242", "made.json").sessionId, json("starts", "4242", "made.json").refused],
    [session, "busy"],
  );
});

test("words wait for the controller, and refusals, cancels and expiry are written", async (t) => {
  const { h, plugin, channel, json } = setup(t);
  h.agents.set(session, { id: session });
  const dir = path.join(channel, "prompts", session);
  fs.mkdirSync(dir, { recursive: true });
  const put = (id, extra = {}) =>
    fs.writeFileSync(path.join(dir, `${id}.json`), JSON.stringify({ id, text: id, at: 1, expiresAt: Date.now() + 60_000, ...extra }));
  put("p-refused");
  plugin.tick();
  assert.equal(json("prompts", session, "p-refused.json").takenAt, undefined, "no controller yet: left waiting");
  h.ctx.controller = {
    prompt: async () => {
      throw new Error("session is closed");
    },
  };
  put("p-cancelled");
  fs.writeFileSync(path.join(dir, "p-cancelled.cancel"), "{}");
  put("p-expired", { expiresAt: 1 });
  plugin.tick();
  await until(() => json("prompts", session, "p-refused.json").refused);
  assert.match(json("prompts", session, "p-refused.json").refused, /session is closed/);
  assert.equal(typeof json("prompts", session, "p-cancelled.json").cancelledAt, "number");
  assert.equal(typeof json("prompts", session, "p-expired.json").expiredAt, "number");
});

test("a call to Agent HUD's MCP tools leaves a note of its caller while it runs", async (t) => {
  const { h, files, json } = setup(t);
  const exec = {
    name: "mcp__agent-hud__send_message",
    arguments: { to: "x", text: "hi" },
    agent: { id: session },
    callId: "call-1",
  };
  let seen;
  await h.waterfall("tools/execute", exec, () => {
    seen = files("calls", "4242").map((file) => json("calls", "4242", file));
    return { content: [] };
  });
  assert.equal(seen.length, 1);
  assert.equal(seen[0].tool, "send_message");
  assert.equal(seen[0].sessionId, session);
  assert.deepEqual(seen[0].arguments, { to: "x", text: "hi" });
  assert.deepEqual(files("calls", "4242"), [], "the note goes when the call ends");
  await h.waterfall("tools/execute", { ...exec, name: "bash" }, () => {
    assert.deepEqual(files("calls", "4242"), [], "other tools leave no note");
  });
});

function question(signal) {
  return {
    questions: [
      {
        id: "q1",
        question: "Which color?",
        header: "Color",
        options: [{ label: "Blue", description: "Calm" }, { label: "Red" }],
      },
    ],
    agent: { id: session },
    signal,
  };
}

test("the HUD's answer wins a question and takes the client's card away", async (t) => {
  const { h, channel, files, json } = setup(t);
  const request = question(new AbortController().signal);
  let card;
  const asked = h.waterfall("user-questions/request", request, () => {
    card = request.signal;
    return new Promise((_, reject) =>
      request.signal.addEventListener("abort", () => reject(request.signal.reason)),
    );
  });
  const name = await until(() => files("asks").find((file) => file.endsWith(".json")));
  const ask = json("asks", name);
  assert.equal(ask.kind, "question");
  assert.equal(ask.sessionId, session);
  assert.equal(ask.host, 4242);
  assert.equal(ask.timed, false);
  assert.deepEqual(ask.questions[0].options, [{ label: "Blue", description: "Calm" }, { label: "Red" }]);
  fs.writeFileSync(
    path.join(channel, "asks", name.replace(".json", ".answer")),
    JSON.stringify({ answers: [{ id: "q1", selected: ["Red"] }] }),
  );
  assert.deepEqual(await asked, { answers: [{ id: "q1", selected: ["Red"] }] });
  assert.equal(card.aborted, true, "the client's card was withdrawn");
  await until(() => files("asks").length === 0);
});

test("the client's answer wins a question, and the HUD's card goes away", async (t) => {
  const { h, files } = setup(t);
  let answer;
  const asked = h.waterfall("user-questions/request", question(new AbortController().signal), () =>
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  await until(() => answer && files("asks").length === 1);
  answer({ answers: [{ id: "q1", selected: ["Blue"] }] });
  assert.deepEqual(await asked, { answers: [{ id: "q1", selected: ["Blue"] }] });
  assert.deepEqual(files("asks"), []);
});

test("a wrong answer from the HUD is ignored", async (t) => {
  const { h, channel, files } = setup(t);
  let answer;
  const asked = h.waterfall("user-questions/request", question(new AbortController().signal), () =>
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  const name = await until(() => files("asks").find((file) => file.endsWith(".json")));
  fs.writeFileSync(path.join(channel, "asks", name.replace(".json", ".answer")), JSON.stringify({ answers: [{ id: "other", selected: [] }] }));
  await until(() => !files("asks").some((file) => file.endsWith(".answer")));
  answer({ answers: [{ id: "q1", selected: ["Blue"] }] });
  assert.equal((await asked).answers[0].selected[0], "Blue");
});

test("with no client to answer, the HUD answers while the app watches", async (t) => {
  const { h, channel, files } = setup(t);
  const nobody = () => Promise.reject(Object.assign(new Error("no answerer"), { code: "NO_PROVIDER" }));
  await assert.rejects(h.waterfall("user-questions/request", question(new AbortController().signal), nobody), /no answerer/);
  fs.writeFileSync(path.join(channel, "app.json"), JSON.stringify({ at: Date.now() }));
  const asked = h.waterfall("user-questions/request", question(new AbortController().signal), nobody);
  const name = await until(() => files("asks").find((file) => file.endsWith(".json")));
  fs.writeFileSync(path.join(channel, "asks", name.replace(".json", ".answer")), JSON.stringify({ answers: [{ id: "q1", selected: [], custom: "green" }] }));
  assert.deepEqual(await asked, { answers: [{ id: "q1", selected: [], custom: "green" }] });
});

test("a cancelled question ends the HUD's card too", async (t) => {
  const { h, files } = setup(t);
  const controller = new AbortController();
  const request = question(controller.signal);
  let listening = false;
  const asked = h.waterfall("user-questions/request", request, () =>
    new Promise((_, reject) => {
      request.signal.addEventListener("abort", () => reject(new Error("aborted")));
      listening = true;
    }),
  );
  await until(() => listening && files("asks").length === 1);
  controller.abort();
  await assert.rejects(asked, /aborted/);
  assert.deepEqual(files("asks"), []);
});

test("an approval shows the call it is about, and the HUD can reject it", async (t) => {
  const { h, channel, files, json } = setup(t);
  await h.waterfall(
    "tools/pre-execute",
    { name: "bash", callId: "call-7", arguments: { command: "rm -rf build" }, agent: { id: session } },
    () => ({ kind: "allow" }),
  );
  const request = {
    agent: { id: session },
    toolName: "bash",
    callId: "call-7",
    reason: "escalate sandbox to workspace-write: tidy",
    displayReason: { en: "Allow this operation", zh: "允许本次操作" },
    signal: new AbortController().signal,
  };
  let card;
  const decided = h.waterfall("approval/request", request, () => {
    card = request.signal;
    return new Promise((resolve) => request.signal.addEventListener("abort", () => resolve("cancelled")));
  });
  const name = await until(() => files("asks").find((file) => file.endsWith(".json")));
  const ask = json("asks", name);
  assert.equal(ask.kind, "approval");
  assert.equal(ask.toolName, "bash");
  assert.equal(ask.arguments, JSON.stringify({ command: "rm -rf build" }));
  assert.deepEqual(ask.displayReason, { en: "Allow this operation", zh: "允许本次操作" });
  fs.writeFileSync(path.join(channel, "asks", name.replace(".json", ".answer")), JSON.stringify("maybe"));
  await wait(30);
  fs.writeFileSync(path.join(channel, "asks", name.replace(".json", ".answer")), JSON.stringify("rejected"));
  assert.equal(await decided, "rejected");
  assert.equal(card.aborted, true);
});

test("a subagent's question and a host that is stopping pass straight through", async (t) => {
  const { h, plugin, files } = setup(t);
  const child = { ...question(new AbortController().signal), agent: { id: "session-child", parent: {} } };
  assert.equal(await h.waterfall("user-questions/request", child, () => "client"), "client");
  plugin.stop();
  assert.equal(await h.waterfall("user-questions/request", question(new AbortController().signal), () => "client"), "client");
  assert.deepEqual(files("asks"), []);
});

test("a broken agents service never throws out of a timer", (t) => {
  const { h, plugin } = setup(t);
  h.ctx.agents.list = () => {
    throw new Error("agents are gone");
  };
  plugin.tick();
  h.ctx.agents = undefined;
  plugin.tick();
});

test("a session is archived in Harness and restored, and one at work is left for later", async (t) => {
  const { channel, h, plugin, json } = setup(t);
  const asked = [];
  const registry = {
    async archiveSession(id) {
      assert.equal(this, registry);
      if (id === "session-busy")
        throw Object.assign(new Error("the session is active (turn)"), {
          name: "WorkspaceActiveSessionError",
        });
      if (id === "session-gone") throw new Error("no such session");
      asked.push(["archive", id]);
    },
    async unarchiveSession(id) {
      asked.push(["restore", id]);
    },
  };
  h.ctx.workspaces = registry;
  const folder = path.join(channel, "archives", "4242");
  fs.mkdirSync(folder, { recursive: true });
  const leave = (name, request) =>
    fs.writeFileSync(
      path.join(folder, `${name}.json`),
      JSON.stringify({ at: Date.now(), expiresAt: Date.now() + 5_000, ...request }),
    );
  leave("a", { sessionId: session, archived: true });
  leave("b", { sessionId: session, archived: false });
  leave("busy", { sessionId: "session-busy", archived: true });
  leave("gone", { sessionId: "session-gone", archived: true });
  leave("late", { sessionId: session, archived: true, expiresAt: Date.now() - 1 });
  leave("odd", { sessionId: "../x", archived: true });
  plugin.tick();
  await wait(20);
  plugin.tick();
  assert.deepEqual(asked, [
    ["archive", session],
    ["restore", session],
  ]);
  const outcome = (name) => json("archives", "4242", `${name}.json`);
  assert.equal(typeof outcome("a").doneAt, "number");
  assert.equal(typeof outcome("b").doneAt, "number");
  assert.equal(outcome("busy").active, true);
  assert.match(outcome("gone").refused, /no such session/);
  assert.equal(outcome("gone").active, undefined);
  for (const name of ["late", "odd"]) assert.equal(outcome(name).takenAt, undefined);
});

test("a host with no registry says it cannot archive", (t) => {
  const { channel, plugin, json } = setup(t);
  const folder = path.join(channel, "archives", "4242");
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(
    path.join(folder, "a.json"),
    JSON.stringify({ sessionId: session, archived: true, expiresAt: Date.now() + 5_000 }),
  );
  plugin.tick();
  assert.match(json("archives", "4242", "a.json").refused, /cannot archive/);
});

// ---- Agent HUD's MCP tools in the host (agent-hud-tools.mjs) ----

const other = "session-99999999-2222-4333-8444-555555555555";

/**
 * A Harness whose loader has Agent HUD's MCP entry (`entry`, or none), with
 * tools listed in its 0.3 form (`getAll`) or its 0.2 form (`schemas`), and a
 * profile whose own folder may hold a dsh-mcp-client of another version.
 */
function harnessWithTools({ entry, tools = [], seen = () => true, listing = "getAll", client }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "dsh-home-"));
  const profileDir = path.join(root, "profiles", "desktop");
  const runtime = path.join(root, "runtime");
  const anchor = path.join(runtime, "node_modules", "@deepseek-ai", "dsh", "package.json");
  fs.mkdirSync(path.dirname(anchor), { recursive: true });
  fs.mkdirSync(profileDir, { recursive: true });
  fs.writeFileSync(anchor, JSON.stringify({ name: "@deepseek-ai/dsh", version: "0.3.0-rc.2" }));
  const named = tools.map((name) => ({ name }));
  const registry = {
    get: (name, agent) => (tools.includes(name) && seen(agent, name) ? { name } : undefined),
    [listing]: (scope) => (scope === undefined ? named : named.filter(({ name }) => seen(scope, name))),
  };
  const packageDir =
    client?.own === true
      ? path.join(profileDir, "node_modules", "@deepseek-ai", "dsh-mcp-client")
      : path.join(runtime, "node_modules", "@deepseek-ai", "dsh-mcp-client");
  const services = {
    tools: registry,
    profileContext: { name: "desktop", dir: profileDir, installAnchor: anchor, home: root },
    loader: { entries: function* () { if (entry) yield entry; } },
    pluginPackages: {
      packageOf: (specifier, base) => {
        assert.equal(specifier, "@deepseek-ai/dsh-mcp-client");
        assert.equal(base, "file:///profiles/desktop/cordis.yml");
        return client === undefined
          ? undefined
          : { dir: packageDir, version: client.version, manifest: client.manifest };
      },
    },
  };
  return { services, cleanup: () => fs.rmSync(root, { recursive: true, force: true }) };
}

/** Agent HUD's entry as Harness's loader holds it. */
const hudEntry = (fiber, options = {}) => ({
  options: {
    id: "agent-hud",
    name: "@deepseek-ai/dsh-mcp-client",
    config: { serverName: "agent-hud" },
    ...options,
  },
  disabled: options.disabled === true,
  fiber,
  parent: { tree: { ctx: { baseUrl: "file:///profiles/desktop/cordis.yml" } } },
});
const pinned = (version) => ({
  peerDependencies: {
    "@deepseek-ai/cordis": "~4.0.5",
    "@deepseek-ai/dsh-tools": version,
    "@deepseek-ai/dsh-scope": version,
  },
});

test("the host says Agent HUD's tools are there, and each session whether it sees them", (t) => {
  const tools = harnessWithTools({
    entry: hudEntry({ state: 2 }),
    tools: ["read", "mcp__agent-hud__send_message", "mcp__agent-hud__list_sessions"],
    seen: (agent) => agent?.id !== other,
    client: { version: "0.3.0-rc.2", manifest: pinned("0.3.0-rc.2") },
  });
  t.after(tools.cleanup);
  const { h, plugin, json } = setup(t, {}, tools.services);
  h.agents.set(session, { id: session });
  h.agents.set(other, { id: other });
  plugin.tick();
  assert.deepEqual(json("hosts", "4242.json").hudTools, {
    state: "ready",
    profile: "desktop",
    harness: "0.3.0-rc.2",
    client: { version: "0.3.0-rc.2", own: false, peers: ["0.3.0-rc.2"] },
  });
  assert.equal(json("sessions", `${session}.json`).hudTools, true);
  assert.equal(json("sessions", `${other}.json`).hudTools, false);
});

test("a profile's own dsh-mcp-client of another version, turned off by Harness, reads off with both versions", (t) => {
  // Harness 0.2 lists its tools with `schemas`; a row may name the server
  // under an id of its own.
  const tools = harnessWithTools({
    entry: hudEntry(undefined, { id: "my-hud", disabled: true }),
    tools: ["read"],
    listing: "schemas",
    client: { own: true, version: "0.2.2-rc.5", manifest: pinned("0.2.2-rc.5") },
  });
  t.after(tools.cleanup);
  const { h, plugin, json } = setup(t, {}, tools.services);
  h.agents.set(session, { id: session });
  plugin.tick();
  assert.deepEqual(json("hosts", "4242.json").hudTools, {
    state: "off",
    profile: "desktop",
    harness: "0.3.0-rc.2",
    client: { version: "0.2.2-rc.5", own: true, peers: ["0.2.2-rc.5"] },
  });
  assert.equal(json("sessions", `${session}.json`).hudTools, false);
});

test("an entry whose fiber failed reads failed, with Harness's error once it is read", async (t) => {
  const fiber = { state: 3, await: async () => { throw new Error("spawn agent-hud ENOENT"); } };
  const tools = harnessWithTools({ entry: hudEntry(fiber), tools: ["read"] });
  t.after(tools.cleanup);
  const { plugin, json } = setup(t, {}, tools.services);
  plugin.tick();
  assert.equal(json("hosts", "4242.json").hudTools.state, "failed");
  const error = await until(() => {
    plugin.tick();
    return json("hosts", "4242.json").hudTools.error;
  });
  assert.equal(error, "spawn agent-hud ENOENT");
  assert.equal(json("hosts", "4242.json").hudTools.client, undefined, "no package found");
});

test("an entry still loading reads loading; one with no tool after the grace reads no-tools", (t) => {
  let clock = 1_000;
  const fiber = { state: 1 };
  const tools = harnessWithTools({ entry: hudEntry(fiber), tools: ["read"] });
  t.after(tools.cleanup);
  const { plugin, json } = setup(t, { now: () => clock, toolsGraceMs: 20_000 }, tools.services);
  const state = () => {
    plugin.tick();
    return json("hosts", "4242.json").hudTools.state;
  };
  assert.equal(state(), "loading");
  clock += 60_000;
  assert.equal(state(), "loading", "a fiber that is loading is waited for");
  // Active, but its server never connected: given the grace, then said.
  fiber.state = 2;
  assert.equal(state(), "loading");
  clock += 19_000;
  assert.equal(state(), "loading");
  clock += 1_000;
  assert.equal(state(), "no-tools");
});

test("an entry the loader never started reads failed after the grace", (t) => {
  let clock = 1_000;
  const tools = harnessWithTools({ entry: hudEntry(undefined), tools: [] });
  t.after(tools.cleanup);
  const { plugin, json } = setup(t, { now: () => clock, toolsGraceMs: 20_000 }, tools.services);
  plugin.tick();
  assert.equal(json("hosts", "4242.json").hudTools.state, "loading");
  clock += 20_000;
  plugin.tick();
  assert.deepEqual(json("hosts", "4242.json").hudTools, {
    state: "failed",
    profile: "desktop",
    harness: "0.3.0-rc.2",
  });
});

test("no entry for Agent HUD's server reads missing; a Harness with nothing to read says nothing", (t) => {
  const tools = harnessWithTools({ entry: undefined, tools: ["read"] });
  t.after(tools.cleanup);
  const { h, plugin, json } = setup(t, {}, tools.services);
  h.agents.set(session, { id: session });
  plugin.tick();
  assert.equal(json("hosts", "4242.json").hudTools.state, "missing");
  assert.equal(json("sessions", `${session}.json`).hudTools, false);

  // Neither a loader nor a tools service: no record, unknown to the app.
  const bare = setup(t);
  bare.h.agents.set(session, { id: session });
  bare.plugin.tick();
  assert.equal(bare.json("hosts", "4242.json").hudTools, undefined);
  assert.equal(bare.json("sessions", `${session}.json`).hudTools, undefined);
});

test("tools that came after all read ready, whatever the entry says", (t) => {
  const tools = harnessWithTools({ entry: hudEntry({ state: 3, await: async () => {} }), tools: [] });
  t.after(tools.cleanup);
  const { h, plugin, json } = setup(t, {}, tools.services);
  h.agents.set(session, { id: session });
  plugin.tick();
  assert.equal(json("hosts", "4242.json").hudTools.state, "failed");
  // Loaded on demand: only the loader tool is there at first.
  tools.services.tools.getAll = () => [{ name: "mcp__agent-hud__load_tools" }];
  tools.services.tools.get = (name) => (name === "mcp__agent-hud__load_tools" ? { name } : undefined);
  plugin.tick();
  assert.equal(json("hosts", "4242.json").hudTools.state, "ready");
  // A session's answer holds a while, unless the host's tools changed.
  assert.equal(json("sessions", `${session}.json`).hudTools, true);
});

test("a broken loader or tools service never throws out of a check-in", (t) => {
  const broken = () => {
    throw new Error("broken");
  };
  const { h, plugin, json } = setup(t, {}, {
    loader: { entries: broken },
    tools: { getAll: broken, get: broken },
    profileContext: undefined,
  });
  h.agents.set(session, { id: session });
  plugin.tick();
  assert.equal(typeof json("hosts", "4242.json").at, "number");
  assert.equal(typeof json("sessions", `${session}.json`).at, "number");
});

test("a live Harness turn receives a steer before either poll, exactly once", async (t) => {
  let notify;
  let closed = false;
  const watch = (_, options, onChange) => {
    notify = onChange;
    return { on() {}, close() { closed = true; } };
  };
  const { h, plugin, channel, json } = setup(t, { transitionMs: 60_000, watch });
  const agent = { id: session, status: "running", phase: { turn: 11 } };
  h.agents.set(session, agent);
  const calls = [];
  h.ctx.controller = { prompt: async (item) => { calls.push(item.mode); return { accepted: true }; } };
  plugin.tick();
  if (process.platform === "win32") assert.equal(fs.existsSync(path.join(channel,"prompts",session)), false);
  leaveSteer(channel, "wake", "correction", "11");
  const name = process.platform === "win32" ? path.join(session, "wake.json") : "wake.json";
  if (process.platform === "win32") {
    notify("rename", path.join("other", "wake.json"));
    assert.equal(calls.length, 0);
  }
  notify("rename", name);
  notify("change", name);
  await until(() => json("prompts", session, "wake.json").steeredInto === "11");
  plugin.tick();
  assert.deepEqual(calls, ["steer"]);
  agent.status = "idle";
  plugin.tick();
  assert.equal(closed, true);
});
