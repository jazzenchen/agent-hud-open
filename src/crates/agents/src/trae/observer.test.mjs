import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import os from "node:os";
import { createHash } from "node:crypto";
import { receiver, next, parseBindings } from "./observer.cjs";

async function fixture(t, options = {}) {
  const base = await fs.mkdtemp(path.join(os.tmpdir(), "hud-trae-"));
  t.after(() => fs.rm(base, { recursive: true, force: true }));
  // Real layout: <data>/hook-channel is the channel, its sibling
  // <data>/hooks/inbox is the HUD hook inbox. Keep each test's data isolated.
  const root = path.join(base, "data", "hook-channel");
  await fs.mkdir(root, { recursive: true });
  const sessions = options.sessions || ["trae-cn:one", "trae-cn:two"];
  const binding =
    options.binding || { workspace: root, sessions: [...sessions] };
  for (const sessionId of sessions) {
    const native = sessionId.slice(8);
    await fs.mkdir(path.join(root, "prompts", "trae--" + native), {
      recursive: true,
    });
  }
  const flags = {
    selected: options.selected === undefined ? "one" : options.selected,
    agent: false,
    focused: false,
    idle: options.idle === undefined ? true : options.idle,
    windowCount: undefined,
    dirtyText: false,
    dirtyTab: false,
    created: 0,
    terminals: [],
  };
  const statuses = { one: "WaitingInput", two: "WaitingInput", ...(options.statuses || {}) };
  const autos = { one: true, two: true, ...(options.autos || {}) };
  const keys = [];
  const navigations = [];
  const commands = [];
  const envelopes = [];
  const v = {
    env: { uriScheme: "trae-cn" },
    window: {
      state: {
        get focused() {
          return flags.focused;
        },
      },
      get tabGroups() {
        return flags.dirtyTab
          ? { all: [{ tabs: [{ isDirty: true }] }] }
          : { all: [] };
      },
      get terminals() {
        return flags.terminals;
      },
    },
    workspace: {
      isTrusted: true,
      workspaceFolders: [{ uri: { scheme: "file", fsPath: root } }],
      get textDocuments() {
        return [{ isDirty: flags.dirtyText }];
      },
    },
    commands: {
      async executeCommand(name, args, opts) {
        commands.push(name);
        switch (name) {
          case "icube.isAgentWindow":
            return flags.agent;
          case "icube.chat.getWindowTaskState": {
            const state = { idle: flags.idle };
            if (flags.windowCount !== undefined)
              state.runningTaskCount = flags.windowCount;
            return state;
          }
          case "icube.chat.getSessionRunningStatus":
            return statuses[args.sessionId] || "WaitingInput";
          case "icube.chat.localThread.readSelection": {
            const native = args.threadId;
            return {
              code: 0,
              data: {
                threadId: native,
                models: {
                  agent: {
                    mode: autos[native] === false ? "manual" : "auto",
                    fallback: autos[native] === "fallback",
                  },
                },
              },
            };
          }
          case "icube.chat.getCurrentSessionId":
            return flags.selected;
          case "icube.chat.newSessionWithModel": {
            flags.created++;
            if (options.create === false) return { success: false };
            flags.selected = null;
            return { success: true, modelApplied: false };
          }
          case "icube.chat.localThread.navigate": {
            const native = args.targetThreadId;
            navigations.push(native);
            if (!sessions.some((sessionId) => sessionId === "trae-cn:" + native))
              return { navigated: false };
            flags.selected = native;
            return { navigated: true, threadId: native };
          }
          case "workbench.action.chat.icube.open": {
            const nonce = args.query.match(/^Agent HUD wake ([0-9a-f]{32})$/)?.[1];
            assert.ok(nonce, "wake nonce only");
            const ticket = JSON.parse(
              await fs.readFile(path.join(root, "trae-wake", nonce + ".json"), "utf8"),
            );
            if (ticket.probe) {
              const NEW = "newtask000000000000000000";
              const result = ticket.register
                ? {
                    session: false,
                    project: true,
                    registered: ticket.expectedSessionId === "trae-cn:newtask000000000000000000",
                    sessionId:
                      ticket.expectedSessionId === "trae-cn:newtask000000000000000000"
                        ? ticket.expectedSessionId
                        : null,
                    at: Date.now(),
                  }
                : { session: false, project: true, at: Date.now() };
              if (!ticket.register) {
                flags.selected = NEW;
                if (!Object.prototype.hasOwnProperty.call(statuses, NEW))
                  statuses[NEW] = "WaitingInput";
                if (!Object.prototype.hasOwnProperty.call(autos, NEW))
                  autos[NEW] = true;
              }
              await fs.writeFile(
                path.join(root, "trae-wake", nonce + ".result"),
                JSON.stringify(result),
              );
              if (options.onProbe)
                await options.onProbe(ticket, { flags, statuses, autos, sessions });
              if (options.probeBusyMs) {
                flags.idle = false;
                statuses[NEW] = "running";
                const timer = setTimeout(() => {
                  flags.idle = true;
                  statuses[NEW] = "WaitingInput";
                }, options.probeBusyMs);
                timer.unref?.();
              }
              return;
            }
            keys.push({ ...args, target: ticket.sessionId, requestId: ticket.requestId });
            const native = ticket.sessionId.slice(8);
            const box = path.join(root, "prompts", "trae--" + native);
            const file = path.join(box, ticket.requestId + ".json");
            const envelope = JSON.parse(await fs.readFile(file, "utf8"));
            envelope.startedAt = Date.now();
            await fs.writeFile(file, JSON.stringify(envelope));
            if (options.onOpen) await options.onOpen(ticket, statuses, flags);
            else {
              statuses[native] = "running";
              flags.idle = false;
            }
            return;
          }
          default:
            throw Error("Unexpected command " + name);
        }
      },
    },
  };
  const add = async (native, id, extra = {}) => {
    const at = Date.now() - (extra.oldMs || 0);
    const entry = {
      targetSession: "trae-cn:" + native,
      id,
      at,
      expiresAt: at + 60000,
      text: "private body " + id,
      ...extra,
      ...(extra.oldMs ? {} : {}),
    };
    envelopes.push(entry);
    await fs.writeFile(
      path.join(root, "prompts", "trae--" + native, id + ".json"),
      JSON.stringify(entry),
    );
    return entry;
  };
  const hookKey = (sessionId, kind) => {
    const hash = createHash("sha256");
    for (const field of ["trae-cn", sessionId, kind]) {
      const bytes = Buffer.from(field, "utf8");
      const length = Buffer.alloc(8);
      length.writeBigUInt64LE(BigInt(bytes.length));
      hash.update(length);
      hash.update(bytes);
    }
    return hash.digest("hex");
  };
  const hook = async (sessionId, kind, mtimeMs) => {
    const dir = path.join(path.dirname(root), "hooks", "inbox");
    await fs.mkdir(dir, { recursive: true });
    const file = path.join(dir, hookKey(sessionId, kind) + ".json");
    await fs.writeFile(file, "{}");
    const seconds = mtimeMs / 1000;
    await fs.utimes(file, seconds, seconds);
  };
  return {
    root,
    flags,
    statuses,
    autos,
    keys,
    navigations,
    commands,
    envelopes,
    v,
    binding,
    add,
    hook,
    open: (override) => receiver(v, root, override || binding),
    async presence() {
      const dir = path.join(root, "observers");
      const names = await fs.readdir(dir).catch(() => []);
      if (!names.length) return null;
      return JSON.parse(await fs.readFile(path.join(dir, names[names.length - 1]), "utf8"));
    },
  };
}

test("bindings accept the old single shape, several ids and reject malformed lists", () => {
  const root = path.resolve("fixture-root");
  assert.deepEqual(parseBindings({ workspace: root, sessionId: "trae-cn:a" }), {
    workspace: root,
    sessions: ["trae-cn:a"],
    allowStart: false,
  });
  assert.deepEqual(
    parseBindings({
      workspace: root,
      sessionId: "trae-cn:a",
      sessions: ["trae-cn:a", "trae-cn:b"],
    }),
    { workspace: root, sessions: ["trae-cn:a", "trae-cn:b"], allowStart: false },
  );
  assert.equal(
    parseBindings({ workspace: root, sessionId: "trae-cn:a", allowStart: true }).allowStart,
    true,
  );
  assert.equal(
    parseBindings({ workspace: root, sessionId: "trae-cn:a", allowStart: "yes" }),
    null,
  );
  assert.equal(parseBindings({ workspace: root, sessions: ["trae-cn:a", "bad"] }), null);
  assert.equal(parseBindings({ workspace: root, sessions: [] }), null);
  assert.equal(parseBindings({ workspace: root, sessionId: "trae:a" }), null);
});

test("an explicit same-project start creates once, probes, registers and persists only a HUD binding", async (t) => {
  const w = await fixture(t, {
    sessions: ["trae-cn:one"],
    binding: { workspace: "", sessionId: "trae-cn:one", allowStart: true },
  });
  w.binding.workspace = w.root;
  w.flags.terminals.push({ name: "already open idle shell" });
  const startRoot = path.join(w.root, "trae-start");
  const requestId = "11111111-2222-4333-8444-555555555555";
  await fs.mkdir(path.join(startRoot, "requests"), { recursive: true });
  await fs.writeFile(
    path.join(startRoot, "requests", requestId + ".json"),
    JSON.stringify({ version: 1, requestId, workspace: w.root, at: Date.now() }),
  );
  const r = w.open();
  await r.step();
  const result = JSON.parse(
    await fs.readFile(path.join(startRoot, "results", requestId + ".json"), "utf8"),
  );
  assert.equal(result.ok, true);
  assert.equal(result.requestId, requestId);
  assert.equal(result.sessionId, "trae-cn:newtask000000000000000000");
  assert.equal(w.flags.created, 1);
  assert.equal(w.keys.length, 0, "no random prompt was handed to a task");
  assert.equal(w.envelopes.length, 0, "start never carries the body in HUD files");
  const capability = JSON.parse(
    await fs.readFile(path.join(startRoot, "capability.json"), "utf8"),
  );
  assert.equal(capability.allowStart, true);
  assert.equal(capability.workspace, w.root);
  assert.deepEqual(capability.sessions, [
    "trae-cn:one",
    "trae-cn:newtask000000000000000000",
  ]);
  const bindings = await fs.readdir(path.join(startRoot, "bindings"));
  assert.equal(bindings.length, 1);
  const own = JSON.parse(
    await fs.readFile(path.join(startRoot, "bindings", bindings[0]), "utf8"),
  );
  assert.deepEqual(own.sessions, capability.sessions);
  const heartbeat = await w.presence();
  assert.ok(heartbeat.sessions.includes("one"));
  assert.ok(heartbeat.sessions.includes("newtask000000000000000000"));
  assert.ok(
    heartbeat.sessions.every((id) => !id.startsWith("trae-cn:")),
    "heartbeat carries native ids while capability keeps prefixed ids",
  );
  await r.step();
  assert.equal(w.flags.created, 1, "same request id never creates twice");
  await r.dispose();
});

test("a transiently busy new task is sampled until three consecutive stable Auto WaitingInput samples", async (t) => {
  const w = await fixture(t, {
    sessions: ["trae-cn:one"],
    binding: { workspace: "", sessionId: "trae-cn:one", allowStart: true },
    probeBusyMs: 800,
  });
  w.binding.workspace = w.root;
  const startRoot = path.join(w.root, "trae-start");
  const requestId = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
  await fs.mkdir(path.join(startRoot, "requests"), { recursive: true });
  await fs.writeFile(
    path.join(startRoot, "requests", requestId + ".json"),
    JSON.stringify({ version: 1, requestId, workspace: w.root, at: Date.now() }),
  );
  const r = w.open();
  const started = Date.now();
  await r.step();
  const elapsed = Date.now() - started;
  const result = JSON.parse(
    await fs.readFile(path.join(startRoot, "results", requestId + ".json"), "utf8"),
  );
  assert.equal(result.ok, true);
  assert.equal(result.sessionId, "trae-cn:newtask000000000000000000");
  assert.equal(w.flags.created, 1);
  assert.equal(w.keys.length, 0);
  // Two probe phases each stay busy for 800ms before three stable samples
  // can accumulate; the start must wait rather than fail or create again.
  assert.ok(elapsed >= 1800, "waited for both transient busy phases, took " + elapsed);
  assert.ok(elapsed < 8000, "finished inside the stable window, took " + elapsed);
  await fs.mkdir(path.join(w.root, "prompts", "trae--newtask000000000000000000"), {
    recursive: true,
  });
  await w.add("newtask000000000000000000", "m-new");
  await r.step();
  assert.equal(w.flags.created, 1);
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:newtask000000000000000000");
  await r.dispose();
});

test("a start with an explicitly non-Auto new task fails and safely recovers the original binding", async (t) => {
  const NEW = "newtask000000000000000000";
  const w = await fixture(t, {
    sessions: ["trae-cn:one"],
    binding: { workspace: "", sessionId: "trae-cn:one", allowStart: true },
    autos: { [NEW]: false },
  });
  w.binding.workspace = w.root;
  const startRoot = path.join(w.root, "trae-start");
  const requestId = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";
  await fs.mkdir(path.join(startRoot, "requests"), { recursive: true });
  await fs.writeFile(
    path.join(startRoot, "requests", requestId + ".json"),
    JSON.stringify({ version: 1, requestId, workspace: w.root, at: Date.now() }),
  );
  const r = w.open();
  const started = Date.now();
  await r.step();
  const elapsed = Date.now() - started;
  const result = JSON.parse(
    await fs.readFile(path.join(startRoot, "results", requestId + ".json"), "utf8"),
  );
  assert.equal(result.ok, false);
  assert.equal(result.reason, "new task is not stable Auto WaitingInput");
  assert.equal(w.flags.created, 1);
  assert.equal(w.keys.length, 0);
  assert.ok(elapsed < 4000, "explicit non-Auto is refused at once, took " + elapsed);
  assert.equal(w.flags.selected, NEW);
  assert.equal(await r.check(), "stranger");
  await w.add("one", "m-after");
  await r.step();
  assert.deepEqual(w.navigations, ["one"]);
  assert.equal(w.flags.selected, "one");
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:one");
  assert.equal(w.keys[0].requestId, "m-after");
  assert.equal(w.flags.created, 1);
  assert.equal(
    JSON.parse(
      await fs.readFile(path.join(startRoot, "results", requestId + ".json"), "utf8"),
    ).ok,
    false,
  );
  await r.dispose();
});

test("a start that lands on another selected task fails at once and recovery never overrides that selection", async (t) => {
  const w = await fixture(t, {
    sessions: ["trae-cn:two"],
    selected: "two",
    binding: { workspace: "", sessionId: "trae-cn:two", allowStart: true },
    onProbe: (ticket, { flags }) => {
      if (!ticket.register) flags.selected = "two";
    },
  });
  w.binding.workspace = w.root;
  const startRoot = path.join(w.root, "trae-start");
  const requestId = "cccccccc-dddd-4eee-8fff-000000000000";
  await fs.mkdir(path.join(startRoot, "requests"), { recursive: true });
  await fs.writeFile(
    path.join(startRoot, "requests", requestId + ".json"),
    JSON.stringify({ version: 1, requestId, workspace: w.root, at: Date.now() }),
  );
  const r = w.open();
  const started = Date.now();
  await r.step();
  const elapsed = Date.now() - started;
  const result = JSON.parse(
    await fs.readFile(path.join(startRoot, "results", requestId + ".json"), "utf8"),
  );
  assert.equal(result.ok, false);
  assert.equal(w.flags.created, 1);
  assert.equal(w.keys.length, 0);
  assert.deepEqual(w.navigations, []);
  assert.ok(elapsed < 4000, "wrong selected id is refused at once, took " + elapsed);
  await r.step();
  assert.deepEqual(w.navigations, []);
  assert.equal(w.flags.selected, "two");
  assert.equal(w.flags.created, 1);
  await w.add("two", "m-two");
  await r.step();
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:two");
  assert.equal(w.keys[0].requestId, "m-two");
  assert.equal(w.flags.created, 1);
  await r.dispose();
});

test("start is unavailable without explicit enable, wrong project, or failed native create", async (t) => {
  const off = await fixture(t, {
    sessions: ["trae-cn:one"],
    binding: { workspace: "", sessionId: "trae-cn:one" },
  });
  off.binding.workspace = off.root;
  const noEnable = off.open();
  await noEnable.step();
  assert.equal(
    await fs.access(path.join(off.root, "trae-start", "capability.json")).then(
      () => true,
      () => false,
    ),
    false,
  );
  await noEnable.dispose();

  const failed = await fixture(t, {
    sessions: ["trae-cn:one"],
    binding: { workspace: "", sessionId: "trae-cn:one", allowStart: true },
    create: false,
  });
  failed.binding.workspace = failed.root;
  const bad = path.join(failed.root, "trae-start", "requests");
  await fs.mkdir(bad, { recursive: true });
  const wrongId = "22222222-2222-4333-8444-555555555555";
  await fs.writeFile(
    path.join(bad, wrongId + ".json"),
    JSON.stringify({ version: 1, requestId: wrongId, workspace: "C:\\elsewhere", at: Date.now() }),
  );
  const refused = failed.open();
  await refused.step();
  assert.equal(failed.flags.created, 0);
  await fs.rm(path.join(bad, wrongId + ".json"));
  const failedId = "33333333-2222-4333-8444-555555555555";
  await fs.writeFile(
    path.join(bad, failedId + ".json"),
    JSON.stringify({ version: 1, requestId: failedId, workspace: failed.root, at: Date.now() }),
  );
  await refused.step();
  const result = JSON.parse(
    await fs.readFile(path.join(failed.root, "trae-start", "results", failedId + ".json"), "utf8"),
  );
  assert.equal(result.ok, false);
  assert.equal(failed.flags.created, 1);
  await refused.step();
  assert.equal(failed.flags.created, 1, "a failed create is not retried");
  await refused.dispose();
});

test("explicit start is not offered or claimed while a stranger or busy task owns the window", async (t) => {
  for (const options of [
    { selected: "stranger" },
    { statuses: { one: "running" } },
  ]) {
    const w = await fixture(t, {
      sessions: ["trae-cn:one"],
      binding: { workspace: "", sessionId: "trae-cn:one", allowStart: true },
      ...options,
    });
    w.binding.workspace = w.root;
    const requestId = "44444444-2222-4333-8444-555555555555";
    const requests = path.join(w.root, "trae-start", "requests");
    await fs.mkdir(requests, { recursive: true });
    await fs.writeFile(
      path.join(requests, requestId + ".json"),
      JSON.stringify({ version: 1, requestId, workspace: w.root, at: Date.now() }),
    );
    const r = w.open();
    await r.step();
    assert.equal(w.flags.created, 0, JSON.stringify(options));
    assert.equal(
      await fs.access(path.join(w.root, "trae-start", "results", requestId + ".json")).then(
        () => true,
        () => false,
      ),
      false,
    );
    await r.dispose();
  }
});

test("only the target takes the oldest pending item, including sub-millisecond ties", async (t) => {
  const w = await fixture(t);
  const at = Date.now();
  await w.add("one", "m-1", { at, subMsNanos: 80 });
  await w.add("one", "m-2", { at, subMsNanos: 20 });
  await w.add("one", "m-3", { at: at - 500, targetSession: "trae-cn:other" });
  await w.add("one", "m-4", { at: at - 500, expiresAt: at });
  await w.add("one", "m-5", { at: at - 500, startedAt: at });
  const box = path.join(w.root, "prompts", "trae--one");
  assert.equal((await next(box, "trae-cn:one", Date.now())).id, "m-2");
  await fs.writeFile(path.join(box, "m-2.cancel"), "");
  assert.equal((await next(box, "trae-cn:one", Date.now())).id, "m-1");
  await fs.writeFile(path.join(box, "m-1.claim"), "");
  assert.equal(await next(box, "trae-cn:one", Date.now()), undefined);
});

test("heartbeat lists every wakeable bound Auto task and does not navigate while idle", async (t) => {
  const w = await fixture(t);
  w.autos.two = false;
  const r = w.open();
  await r.step();
  assert.equal(w.navigations.length, 0);
  assert.equal(w.keys.length, 0);
  assert.deepEqual((await w.presence()).sessions, ["one"]);
  w.autos.two = true;
  await r.step();
  assert.deepEqual((await w.presence()).sessions, ["one", "two"]);
  assert.equal(w.navigations.length, 0);
  await r.dispose();
});

test("two idle bound tasks are navigated to and woken one after another without waiting for Stop", async (t) => {
  const w = await fixture(t);
  await w.add("one", "m-1");
  await w.add("two", "m-2");
  const r = w.open();
  await r.step();
  assert.equal(w.navigations.length, 0, "already selected task needs no switch");
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:one");
  assert.equal(w.keys[0].requestId, "m-1");
  assert.match(w.keys[0].query, /^Agent HUD wake [a-f0-9]{32}$/);

  // Task one is still running (no Stop); task two is idle and bound.
  assert.equal(w.statuses.one, "running");
  assert.equal(w.flags.idle, false);
  await r.step();
  assert.deepEqual(w.navigations, ["two"]);
  assert.equal(w.keys.length, 2);
  assert.equal(w.keys[1].target, "trae-cn:two");
  assert.equal(w.keys[1].requestId, "m-2");

  // One finishes: heartbeat lists it again, but nothing pending means no switch.
  w.statuses.one = "WaitingInput";
  const before = w.navigations.length;
  await r.step();
  assert.equal(w.navigations.length, before);
  assert.deepEqual((await w.presence()).sessions, ["one"]);

  // A new mailbox item reuses the idle bound task.
  await w.add("one", "m-3");
  await r.step();
  assert.deepEqual(w.navigations, ["two", "one"]);
  assert.equal(w.keys.length, 3);
  assert.equal(w.keys[2].target, "trae-cn:one");
  assert.equal(w.keys[2].requestId, "m-3");
  await r.dispose();
});

test("a quick-ended HUD-woken task stops explaining a busy window once its grace expires", async (t) => {
  const w = await fixture(t);
  await w.add("one", "m-1");
  const realNow = Date.now;
  let now = realNow();
  Date.now = () => now;
  const r = w.open();
  try {
    await r.step();
    assert.equal(w.keys.length, 1);
    // It finishes quickly, before any survey observes its busy status.
    w.statuses.one = "WaitingInput";
    w.flags.idle = true;
    now += 15_001;
    await r.step();
    assert.deepEqual((await w.presence()).sessions, ["one", "two"]);
    // Later it is busy for another reason: the stale woken entry must not
    // let this receiver switch away and wake another task in parallel.
    w.statuses.one = "running";
    w.flags.idle = false;
    await w.add("two", "m-2");
    await r.step();
    assert.equal(w.keys.length, 1, "no stale HUD explanation for a busy task");
    assert.equal(w.navigations.length, 0);
  } finally {
    Date.now = realNow;
    await r.dispose();
  }
});

test("foreground, dirty editors, stranger selection, unknown busy and non-IDE are refused", async (t) => {
  const w = await fixture(t);
  await w.add("one", "m-1");
  const r = w.open();
  const refused = [
    () => (w.flags.focused = true),
    () => (w.flags.dirtyText = true),
    () => (w.flags.dirtyTab = true),
    () => (w.flags.agent = true),
    () => (w.flags.selected = "stranger"),
    () => (w.statuses.two = "running"),
  ];
  const resets = [
    () => (w.flags.focused = false),
    () => (w.flags.dirtyText = false),
    () => (w.flags.dirtyTab = false),
    () => (w.flags.agent = false),
    () => (w.flags.selected = "one"),
    () => (w.statuses.two = "WaitingInput"),
  ];
  for (let i = 0; i < refused.length; i++) {
    refused[i]();
    await r.step();
    assert.equal(w.keys.length, 0, "case " + i);
    assert.equal(w.navigations.length, 0, "case " + i);
    resets[i]();
  }
  await r.step();
  assert.equal(w.keys.length, 1);
  await r.dispose();
});

test("same-session senders are woken one at a time and two receivers submit only once", async (t) => {
  const w = await fixture(t, { sessions: ["trae-cn:one"], binding: { workspace: "", sessionId: "trae-cn:one" } });
  w.binding.workspace = w.root;
  await w.add("one", "m-1");
  await w.add("one", "m-2");
  const a = w.open();
  const b = w.open();
  await Promise.all([a.step(), b.step()]);
  await a.step();
  await b.step();
  assert.equal(w.keys.length, 1, "competing receivers and two senders submit one envelope");
  assert.equal(w.keys[0].requestId, "m-1");
  assert.equal((await w.presence()).sessions.length, 0);

  // Same session is busy (known woken): the second item waits.
  await a.step();
  assert.equal(w.keys.length, 1);

  // A Stop returns it to WaitingInput; the next queued item is woken once.
  w.statuses.one = "WaitingInput";
  w.flags.idle = true;
  await a.step();
  assert.equal(w.keys.length, 2);
  assert.equal(w.keys[1].requestId, "m-2");
  await a.dispose();
  await b.dispose();
});

test("the real hook ticket keeps the target, request id and workspace of the chosen task", async (t) => {
  const w = await fixture(t);
  await w.add("two", "m-9");
  w.flags.selected = "one";
  const r = w.open();
  await r.step();
  assert.deepEqual(w.navigations, ["two"]);
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:two");
  assert.equal(w.keys[0].requestId, "m-9");
  const tickets = await fs.readdir(path.join(w.root, "trae-wake"));
  assert.deepEqual(tickets, []);
  // The owned .wake marker stays after a submission so no window resends an
  // ambiguous attempt; the hook ticket itself has been cleaned.
  assert.equal(
    (await fs.readdir(path.join(w.root, "prompts", "trae--two"))).some((n) =>
      n.endsWith(".wake"),
    ),
    true,
  );
  await r.dispose();
});

test("when a Stop claims the envelope first the extension sends no wake and releases only its own marker", async (t) => {
  const w = await fixture(t, { sessions: ["trae-cn:one"], binding: { workspace: "", sessionId: "trae-cn:one" } });
  w.binding.workspace = w.root;
  await w.add("one", "m-race");
  const r = w.open();
  const invoke = w.v.commands.executeCommand;
  let claimed = false;
  w.v.commands.executeCommand = async (...args) => {
    const [name] = args;
    const box = path.join(w.root, "prompts", "trae--one");
    const names = await fs.readdir(box);
    if (
      !claimed &&
      name === "icube.chat.getCurrentSessionId" &&
      names.some((file) => file.endsWith(".wake"))
    ) {
      claimed = true;
      const file = path.join(box, "m-race.json");
      const envelope = JSON.parse(await fs.readFile(file, "utf8"));
      envelope.takenAt = Date.now();
      envelope.startedAt = Date.now();
      await fs.writeFile(file, JSON.stringify(envelope));
    }
    return invoke(...args);
  };
  await r.step();
  assert.equal(w.keys.length, 0);
  assert.equal(
    (await fs.readdir(path.join(w.root, "prompts", "trae--one"))).some((file) =>
      file.endsWith(".wake"),
    ),
    false,
  );
  assert.deepEqual(await fs.readdir(path.join(w.root, "trae-wake")), []);
  await r.dispose();
});

test("V2 hook mtimes exclude a running woken task and let another bound Auto task run while the window stays busy", async (t) => {
  let w;
  w = await fixture(t, {
    onOpen: async (ticket, statuses, flags) => {
      // V2: getSessionRunningStatus stays WaitingInput for every task, and
      // the window only says idle=false while our woken task runs.
      flags.idle = false;
      await w.hook(ticket.sessionId, "session-observation", Date.now() + 1_000);
    },
  });
  await w.add("one", "m-one");
  const r = w.open();
  await r.step();
  assert.equal(w.keys.length, 1);
  assert.equal(w.keys[0].target, "trae-cn:one");
  assert.equal(w.statuses.one, "WaitingInput");
  assert.equal(w.flags.idle, false);
  let state = await r.survey();
  assert.equal(state.status, "ready");
  assert.deepEqual(state.wakeable, ["trae-cn:two"]);
  assert.equal(await r.check(), "ready");

  // Another already-bound idle Auto task can be navigated to and woken while
  // the first still runs.
  await w.add("two", "m-two");
  await r.step();
  assert.deepEqual(w.navigations, ["two"]);
  assert.equal(w.keys.length, 2);
  assert.equal(w.keys[1].target, "trae-cn:two");
  state = await r.survey();
  assert.deepEqual(state.wakeable, []);
  assert.equal(await r.check(), "busy");

  // Task one completes first while task two still runs and the window stays
  // busy: one becomes wakeable again, two's busy credential is not revoked.
  await w.hook("trae-cn:one", "completion", Date.now() + 2_000);
  state = await r.survey();
  assert.equal(state.status, "ready");
  assert.deepEqual(state.wakeable, ["trae-cn:one"]);
  assert.equal(w.flags.idle, false);
  // Task two completes too: both are wakeable again.
  await w.hook("trae-cn:two", "completion", Date.now() + 2_000);
  w.flags.idle = true;
  state = await r.survey();
  assert.deepEqual(state.wakeable, ["trae-cn:one", "trae-cn:two"]);
  await r.dispose();
});

test("V2 stale or wrong-id hook evidence never explains a busy window", async (t) => {
  let w;
  w = await fixture(t, {
    onOpen: async (ticket, statuses, flags) => {
      flags.idle = false;
      // Only an observation older than this turn's startedAt exists for the
      // target, plus a fresh observation for a different id.
      await w.hook(ticket.sessionId, "session-observation", Date.now() - 10_000);
      await w.hook("trae-cn:other", "session-observation", Date.now() + 1_000);
    },
  });
  await w.add("one", "m-stale");
  const r = w.open();
  await r.step();
  assert.equal(w.keys.length, 1);
  const state = await r.survey();
  assert.equal(state.status, "busy");
  assert.deepEqual(state.wakeable, []);
  assert.equal(await r.check(), "busy");
  await r.dispose();
});
