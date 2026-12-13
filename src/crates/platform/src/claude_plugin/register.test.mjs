// Agent HUD's Claude Code plugin against a stand-in for Claude Code's hooks
// API: a message waits in the channel folder while the session runs a turn,
// so it can still be withdrawn, and goes in one per turn (agent-hud-open #145).
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

/** The plugin as ClaudeChannel::prepare_plugin writes it, for `channel`. */
async function plugin(channel) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "claude-plugin-module-"));
  const file = path.join(folder, "register.ts");
  fs.writeFileSync(
    file,
    fs
      .readFileSync(new URL("register.ts", import.meta.url), "utf8")
      .replace("__AGENT_HUD_CHANNEL_JSON__", JSON.stringify(channel)),
  );
  return (await import(pathToFileURL(file).href)).register;
}

/** Claude Code as far as the plugin uses it, with session `s1`. */
async function session({ surfaces = ["terminal"], turnEvents = true, commandHook, idHook, readHook } = {}) {
  const channel = fs.mkdtempSync(path.join(os.tmpdir(), "claude-channel-"));
  const hooks = new Map();
  const submitted = [];
  // Claude Code's commands, run in order; /model and /effort save the
  // person's choice to the settings, as Claude Code 2.1.341 does.
  const ran = [];
  const config = fs.mkdtempSync(path.join(os.tmpdir(), "claude-config-"));
  const settings = path.join(config, "settings.json");
  fs.writeFileSync(settings, JSON.stringify({ model: "opus", modelSettings: { "claude-opus-5-5": { autoCompactWindow: 1 } } }));
  let currentId = "s1";
  let clock = 1_000;
  let tick;
  const timers = [];
  const $ = {
    session: {
      version: async () => ({ version: "2.1.331" }),
      id: async () => (idHook ? await idHook(currentId) : currentId),
      surfaces: async () => surfaces,
    },
    clock: {
      now: async () => clock++,
      every: (_ms, fn) => {
        tick = fn;
      },
      after: (ms, fn) => {
        const entry = { at: clock + ms, fn, cancelled: false };
        timers.push(entry);
        return {
          cancel() {
            entry.cancelled = true;
          },
        };
      },
    },
    fs: {
      exists: async (file) => fs.existsSync(file),
      read: async (file) => {
        const text = fs.readFileSync(file, "utf8");
        if (readHook) return await readHook(file, text);
        return text;
      },
      write: async (file, text) => {
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, text);
      },
      list: async (folder) =>
        fs.readdirSync(folder, { withFileTypes: true }).map((entry) => ({
          name: entry.name,
          kind: entry.isFile() ? "file" : "directory",
        })),
    },
    env: { get: async (name) => (name === "CLAUDE_CONFIG_DIR" ? config : undefined) },
    command: {
      list: async () => [{ name: "compact", description: "Compact", source: "builtin", extra: 1 }],
      run: async ({ command, args }) => {
        // The switch asks first, unless a hook allows it.
        if (command === "model") {
          const asked = await hooks.get("classic.PreModelSwitch")($, { requested_model: args }, async () => ({ permissionDecision: "ask" }));
          if (asked.permissionDecision !== "allow") throw new Error("would wait on a dialog");
        }
        if (commandHook) await commandHook({ command, args });
        ran.push(`/${command} ${args ?? ""}`.trim());
        const saved = JSON.parse(fs.readFileSync(settings, "utf8"));
        if (command === "model") saved.model = args;
        if (command === "effort") saved.modelSettings["claude-opus-5-5"].effortLevel = args;
        fs.writeFileSync(settings, JSON.stringify(saved));
        return command === "context" ? { context: ["## Context Usage"] } : {};
      },
    },
    prompt: {
      submit: (args) => {
        let settle;
        let fail;
        const answer = new Promise((resolve, reject) => {
          settle = resolve;
          fail = reject;
        });
        submitted.push({ ...args, sessionId: currentId, settle, fail });
        return answer;
      },
    },
  };
  (await plugin(channel))((name, hook) => {
    if (!turnEvents && name.startsWith("turn.")) throw new Error(`Unknown event ${name}`);
    hooks.set(name, hook);
  });
  const fire = (name, e) => hooks.get(name)($, e, async () => ({}));
  await fire("session.start", {});
  const promptsDir = (sid = currentId) => {
    const dir = path.join(channel, "prompts", sid);
    fs.mkdirSync(dir, { recursive: true });
    return dir;
  };
  promptsDir("s1");
  return {
    submitted,
    ran,
    channel,
    settings: () => JSON.parse(fs.readFileSync(settings, "utf8")),
    writeSettings(next) {
      fs.writeFileSync(settings, JSON.stringify(next));
    },
    fire,
    switchSession(nextId) {
      currentId = nextId;
      promptsDir(nextId);
    },
    /** One poll of the channel folder, run to its end. */
    async poll() {
      tick();
      await new Promise((resolve) => setTimeout(resolve, 20));
    },
    /** Advances the fake clock and fires any `clock.after` timers due by then. */
    async advance(ms) {
      clock += ms;
      for (const entry of timers) {
        if (!entry.cancelled && entry.at <= clock) {
          entry.cancelled = true;
          entry.fn();
        }
      }
      await new Promise((resolve) => setTimeout(resolve, 20));
    },
    checkIn(sid = currentId) {
      return JSON.parse(fs.readFileSync(path.join(channel, "sessions", `${sid}.json`), "utf8"));
    },
    send(id, at, more = {}, sid = currentId) {
      fs.writeFileSync(
        path.join(promptsDir(sid), `${id}.json`),
        JSON.stringify({ id, text: `words of ${id}`, at, expiresAt: Date.now() + 3_600_000, ...more }),
      );
    },
    withdraw(id, sid = currentId) {
      fs.writeFileSync(path.join(promptsDir(sid), `${id}.cancel`), "{}");
    },
    state(id, sid = currentId) {
      return JSON.parse(fs.readFileSync(path.join(promptsDir(sid), `${id}.json`), "utf8"));
    },
  };
}

test("a message waits while a turn runs, and goes in one per turn", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "held while the turn runs");
  assert.equal(claude.state("m1").takenAt, undefined);
  // A turn that ended in an error leaves the session idle all the same.
  await claude.fire("turn.complete", { reason: "error", turnId: "t1" });
  await claude.poll();
  assert.deepEqual(
    claude.submitted.map((prompt) => prompt.text),
    ["words of m1"],
  );
  assert.equal(typeof claude.state("m1").takenAt, "number");
  assert.equal(claude.state("m2").takenAt, undefined, "the next waits for this turn");
  claude.submitted[0].settle({});
  await claude.poll();
  assert.equal(typeof claude.state("m1").startedAt, "number");
  await claude.fire("turn.start", { text: "words of m1", turnId: "t2" });
  await claude.fire("turn.complete", { reason: "answer", turnId: "t2" });
  await claude.poll();
  assert.deepEqual(
    claude.submitted.map((prompt) => prompt.text),
    ["words of m1", "words of m2"],
  );
});

test("a held message can still be withdrawn", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.send("m1", 1);
  await claude.poll();
  claude.withdraw("m1");
  await claude.poll();
  assert.equal(typeof claude.state("m1").cancelledAt, "number");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.equal(claude.submitted.length, 0);
});

test("a sub-agent's turns leave the main loop idle", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "", turnId: "a1", agentId: "agent-1" });
  claude.send("m1", 1);
  await claude.poll();
  assert.equal(claude.submitted.length, 1);
});

test("a message Claude Code dropped lets the next one go in", async () => {
  const claude = await session();
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 1);
  claude.submitted[0].settle({ drop: "slash commands are not taken" });
  await claude.poll();
  assert.equal(claude.state("m1").refused, "slash commands are not taken");
  assert.equal(claude.submitted.length, 2);
});

test("a Claude Code without turn events still loads the plugin", async () => {
  const channel = fs.mkdtempSync(path.join(os.tmpdir(), "claude-channel-"));
  const register = await plugin(channel);
  const hooks = new Map();
  register((name, hook) => {
    if (name.startsWith("turn.")) throw new Error(`Unknown event ${name}`);
    hooks.set(name, hook);
  });
  assert.ok(hooks.has("session.start"));
  assert.ok(hooks.has("session.end"));
});

test("a model and thinking level go first, and the person's settings stay", async () => {
  const claude = await session();
  claude.send("m1", 1, { model: "sonnet", effort: "high" });
  await claude.poll();
  assert.deepEqual(claude.ran, ["/model sonnet", "/effort high"]);
  assert.deepEqual(claude.submitted.map((prompt) => prompt.text), ["words of m1"]);
  assert.deepEqual(claude.settings(), { model: "opus", modelSettings: { "claude-opus-5-5": { autoCompactWindow: 1 } } });
  // The person's own /model still asks.
  await assert.rejects(claude.fire("classic.PreModelSwitch", {}).then((answer) => {
    if (answer.permissionDecision !== "allow") throw new Error("asks");
  }));
});

test("a slash command runs in place of words, and one that opens a picker is refused", async () => {
  const claude = await session();
  claude.send("m1", 1, { text: "/context", command: { name: "context", args: "" } });
  await claude.poll();
  assert.deepEqual(claude.ran, ["/context"]);
  assert.equal(claude.submitted.length, 0);
  assert.equal(claude.state("m1").output, "## Context Usage");
  assert.equal(typeof claude.state("m1").startedAt, "number");
  claude.send("m2", 2, { text: "/model", command: { name: "model", args: "" } });
  claude.send("m3", 3);
  await claude.poll();
  assert.match(claude.state("m2").refused, /picker/);
  await claude.poll();
  assert.deepEqual(claude.submitted.map((prompt) => prompt.text), ["words of m3"], "the next is not held");
});

test("the session's commands are listed for Agent HUD", async () => {
  const claude = await session();
  await claude.poll();
  const listed = JSON.parse(fs.readFileSync(path.join(claude.channel, "commands", "s1.json"), "utf8"));
  assert.deepEqual(listed.commands, [{ name: "compact", description: "Compact", source: "builtin" }]);
});

test("a session in the Claude app runs no command: it checks in as words only and refuses one", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  await claude.poll();
  const checkIn = JSON.parse(fs.readFileSync(path.join(claude.channel, "sessions", "s1.json"), "utf8"));
  assert.equal(checkIn.channelVersion, 2);
  assert.equal(fs.existsSync(path.join(claude.channel, "commands", "s1.json")), false);
  claude.send("m1", 1, { model: "sonnet" });
  claude.send("m2", 2);
  await claude.poll();
  assert.match(claude.state("m1").refused, /only in Claude/);
  assert.deepEqual(claude.ran, []);
  await claude.poll();
  assert.deepEqual(claude.submitted.map((prompt) => prompt.text), ["words of m2"]);
});

test("a hung prompt submit pauses check-ins until the session wakes, keeping later messages withdrawable", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  await claude.poll();
  const initialAt = claude.checkIn().at;
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 1);
  assert.equal(typeof claude.state("m1").takenAt, "number");
  assert.equal(claude.state("m1").startedAt, undefined);
  assert.equal(claude.state("m1").refused, undefined);
  assert.equal(claude.state("m2").takenAt, undefined);

  // Neither $.prompt.submit nor turn.start fires within SUBMIT_MS (15s).
  await claude.advance(15_000);
  // 5 more polls would normally refresh the check-in; while stalled it pauses.
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.equal(claude.checkIn().at, initialAt, "check-in pauses while stalled");
  // m1 stays taken (never falsely marked refused since Claude may have enqueued it).
  assert.equal(claude.state("m1").refused, undefined);
  assert.equal(claude.state("m1").startedAt, undefined);
  // m2 stays unclaimed and can still be withdrawn.
  assert.equal(claude.state("m2").takenAt, undefined);
  claude.withdraw("m2");
  await claude.poll();
  assert.equal(typeof claude.state("m2").cancelledAt, "number");

  // Once the session wakes (a turn starts and completes), check-ins and delivery resume.
  claude.send("m3", 3);
  await claude.fire("turn.start", { text: "woke", turnId: "t1" });
  await claude.poll();
  assert.ok(claude.checkIn().at > initialAt, "check-in resumes immediately on wake");
  assert.equal(claude.state("m3").takenAt, undefined, "m3 waits for the active turn");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.deepEqual(
    claude.submitted.map((prompt) => prompt.text),
    ["words of m1", "words of m3"],
  );
});

test("turn.start before SUBMIT_MS cancels the stall timer", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  await claude.poll();
  const initialAt = claude.checkIn().at;
  claude.send("m1", 1);
  await claude.poll();
  await claude.fire("turn.start", { text: "words of m1", turnId: "t1" });
  await claude.advance(20_000);
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.ok(claude.checkIn().at > initialAt, "check-in stays alive when turn.start fired");
});

test("a late drop from a stale submit does not unlock a newer active turn", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  claude.send("m1", 1);
  await claude.poll();
  await claude.advance(15_000);
  // Session wakes up and completes a turn, then takes m2.
  await claude.fire("turn.start", { text: "woke", turnId: "t1" });
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  claude.send("m2", 2);
  claude.send("m3", 3);
  await claude.poll();
  assert.equal(claude.submitted.length, 2);
  claude.submitted[1].settle({});
  await claude.fire("turn.start", { text: "words of m2", turnId: "t2" });
  // Stale m1 submit settles late with a drop: m3 must still wait for m2's turn.
  claude.submitted[0].settle({ drop: "too late" });
  await claude.poll();
  assert.equal(claude.state("m1").refused, "too late");
  assert.equal(claude.state("m3").takenAt, undefined, "m3 still waits while m2 runs");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t2" });
  await claude.poll();
  assert.equal(claude.submitted.length, 3);
});

test("a stale submit settling late does not clear a newer stall", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  await claude.poll();
  claude.send("m1", 1);
  await claude.poll();
  await claude.advance(15_000);
  // Session wakes up and completes a turn, then m2 also hangs and stalls.
  await claude.fire("turn.start", { text: "woke", turnId: "t1" });
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  const afterWakeAt = claude.checkIn().at;
  claude.send("m2", 2);
  await claude.poll();
  await claude.advance(15_000);
  // Old m1 settles late with a drop: must NOT wake m2's stall.
  claude.submitted[0].settle({ drop: "stale" });
  for (let i = 0; i < 6; i++) await claude.poll();
  assert.equal(claude.state("m1").refused, "stale");
  assert.equal(claude.checkIn().at, afterWakeAt, "m2 stall stays paused despite stale m1 settle");
});

test("switching session id resets stall/in-flight state and isolates old timers and commands", async () => {
  let releaseCmd;
  const claude = await session({
    commandHook: () => new Promise((resolve) => (releaseCmd = resolve)),
  });
  await claude.poll();
  // Case A: m1 stalls on s1, then /clear switches to s2 -> s2 must check in and submit.
  claude.send("m1", 1, {}, "s1");
  await claude.poll();
  // Advance only 5s (timer still pending), switch to s2, then advance past 15s:
  // s1's old timer must NOT stall s2.
  await claude.advance(5_000);
  claude.switchSession("s2");
  claude.send("m2", 2, {}, "s2");
  await claude.poll();
  const s2At = claude.checkIn("s2").at;
  assert.deepEqual(
    claude.submitted.map((p) => [p.sessionId, p.text]),
    [
      ["s1", "words of m1"],
      ["s2", "words of m2"],
    ],
  );
  // Settle m2 and start its turn so m2's own timer is cleared; advancing 15s
  // proves s1's old timer was cancelled on switch and cannot stall s2.
  claude.submitted[1].settle({});
  await claude.fire("turn.start", { text: "words of m2", turnId: "t1" });
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.advance(15_000);
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.ok(claude.checkIn("s2").at > s2At, "old s1 timer did not stall s2");

  // Case B: session switches from s2 to s3 while s2's /model command is pending.
  claude.send("m3", 3, { model: "sonnet" }, "s2");
  await claude.poll();
  assert.equal(typeof claude.state("m3", "s2").takenAt, "number");
  claude.switchSession("s3");
  await claude.poll();
  releaseCmd();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.equal(claude.submitted.length, 2, "old s2 prompt must never be submitted into s3");
  assert.equal(claude.state("m3", "s2").startedAt, undefined);
  claude.send("m4", 4, {}, "s3");
  await claude.poll();
  assert.deepEqual(
    claude.submitted.map((p) => [p.sessionId, p.text]),
    [
      ["s1", "words of m1"],
      ["s2", "words of m2"],
      ["s3", "words of m4"],
    ],
  );
});

test("user turn starting while a submit is pending is not unlocked by that submit dropping", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 1);
  // Person starts a turn while m1 is still pending, then m1 drops.
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.submitted[0].settle({ drop: "busy" });
  await claude.poll();
  assert.equal(claude.state("m1").refused, "busy");
  assert.equal(claude.submitted.length, 1, "m2 must wait while the person's turn runs");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.equal(claude.submitted.length, 2);
});

test("an unrelated turn.complete during a pending command does not let another message interleave", async () => {
  let releaseCmd;
  const claude = await session({
    commandHook: () => new Promise((resolve) => (releaseCmd = resolve)),
  });
  claude.send("m1", 1, { model: "sonnet" });
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(typeof claude.state("m1").takenAt, "number");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t0" });
  await claude.poll();
  assert.equal(claude.state("m2").takenAt, undefined, "m2 stays held while m1 runs its command");
  assert.equal(claude.submitted.length, 0);
  releaseCmd();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.deepEqual(claude.submitted.map((p) => p.text), ["words of m1"]);
});

test("without turn events, a late-settling submit resumes check-ins and unlocks the next message", async () => {
  const claude = await session({ surfaces: ["desktop"], turnEvents: false });
  await claude.poll();
  const initialAt = claude.checkIn().at;
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  await claude.advance(15_000);
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.equal(claude.checkIn().at, initialAt, "stalled while m1 hung");
  claude.submitted[0].settle({});
  await claude.poll();
  assert.ok(claude.checkIn().at > initialAt, "check-in resumes on late settle");
  assert.equal(typeof claude.state("m1").startedAt, "number");
  assert.deepEqual(
    claude.submitted.map((p) => p.text),
    ["words of m1", "words of m2"],
  );
});

test("delayed or failing session.id() re-check never submits across a session switch", async () => {
  let idCalls = 0;
  let releaseDelayedId;
  const claude = await session({
    idHook: async (cur) => {
      idCalls++;
      // Call 1: initial poll on s1; Call 2: stillOwns inside submitNow for m1.
      if (idCalls === 2) {
        const captured = cur;
        await new Promise((resolve) => (releaseDelayedId = resolve));
        return captured;
      }
      return cur;
    },
  });
  claude.send("m1", 1, {}, "s1");
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "waiting on delayed session.id()");
  // Switch to s2 and poll (resets session generation) BEFORE m1's delayed id() resolves with "s1".
  claude.switchSession("s2");
  await claude.poll();
  releaseDelayedId();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.equal(claude.submitted.length, 0, "stale m1 must not submit into s2 after delayed id()");
  assert.equal(claude.state("m1", "s1").startedAt, undefined);

  // If session.id() throws right before submit, release owner and keep m1 as taken.
  let armed = true;
  const claude2 = await session({
    idHook: async (cur) => {
      if (armed && claude2.state("m1").takenAt !== undefined) {
        armed = false;
        throw new Error("boom");
      }
      return cur;
    },
  });
  claude2.send("m1", 1);
  await claude2.poll();
  assert.equal(claude2.submitted.length, 0);
  assert.equal(typeof claude2.state("m1").takenAt, "number");
  assert.equal(claude2.state("m1").startedAt, undefined);
  claude2.send("m2", 2);
  await claude2.poll();
  assert.deepEqual(claude2.submitted.map((p) => p.text), ["words of m2"]);
});

test("command finishing during a user turn waits for turn.complete, then submits with a fresh stall timer", async () => {
  let releaseCmd;
  const claude = await session({
    commandHook: () => new Promise((resolve) => (releaseCmd = resolve)),
  });
  await claude.poll();
  claude.send("m1", 1, { model: "sonnet" });
  claude.send("m2", 2);
  await claude.poll();
  // User starts a turn while /model is still pending, then /model completes.
  await claude.fire("turn.start", { text: "user prompt", turnId: "u1" });
  releaseCmd();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.equal(claude.submitted.length, 0, "m1 waits until the user turn completes");
  assert.deepEqual(claude.ran, ["/model sonnet"]);
  // User turn runs longer than SUBMIT_MS (20s): check-ins must stay alive.
  const beforeLongTurn = claude.checkIn().at;
  await claude.advance(20_000);
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.ok(claude.checkIn().at > beforeLongTurn, "check-in stays alive during user turn");
  assert.equal(claude.submitted.length, 0);

  // User turn completes -> m1 submits once without re-running /model, with a fresh stall timer.
  await claude.fire("turn.complete", { reason: "answer", turnId: "u1" });
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.deepEqual(claude.ran, ["/model sonnet"], "command is not re-run");
  assert.deepEqual(claude.submitted.map((p) => p.text), ["words of m1"]);
  const afterSubmitAt = claude.checkIn().at;
  // If m1 now hangs past SUBMIT_MS, stall detection must still fire and pause check-ins.
  await claude.advance(15_000);
  for (let i = 0; i < 5; i++) await claude.poll();
  assert.equal(claude.checkIn().at, afterSubmitAt, "fresh stall timer still pauses check-ins");
  assert.equal(claude.state("m2").takenAt, undefined);
});

test("turn.start on a newly switched session before its first poll is preserved, and stale turn.complete is ignored", async () => {
  const claude = await session();
  await claude.poll();
  claude.switchSession("s2");
  // Person starts a turn on s2 BEFORE the first poll observes s2.
  await claude.fire("turn.start", { text: "user on s2", turnId: "t2" });
  claude.send("m1", 1, {}, "s2");
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "s2's active user turn was not wiped by resetSession");
  // A stale turn.complete from s1's older turn must not end t2.
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "stale turn.complete did not unlock t2");
  // Completing t2 lets m1 go in.
  await claude.fire("turn.complete", { reason: "answer", turnId: "t2" });
  await claude.poll();
  assert.deepEqual(claude.submitted.map((p) => [p.sessionId, p.text]), [["s2", "words of m1"]]);
});

test("switching session mid-command chain aborts later commands and isolates switching/putBack", async () => {
  let releaseModel;
  const claude = await session({
    commandHook: ({ command }) =>
      command === "model" ? new Promise((resolve) => (releaseModel = resolve)) : Promise.resolve(),
  });
  await claude.poll();
  claude.send("m1", 1, { model: "sonnet", effort: "high" }, "s1");
  await claude.poll();
  // Switch to s2 while s1's /model is still in flight.
  claude.switchSession("s2");
  await claude.poll();
  // On s2, a person's own model switch must NOT be auto-allowed by s1's stale switching flag.
  await assert.rejects(
    claude.fire("classic.PreModelSwitch", {}).then((answer) => {
      if (answer.permissionDecision !== "allow") throw new Error("asks");
    }),
  );
  releaseModel();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.deepEqual(claude.ran, ["/model sonnet"], "s1's /effort high must not run after switching to s2");
  assert.equal(claude.submitted.length, 0, "s1's prompt must not be submitted into s2");
  // s1's stale finally must not overwrite settings after losing ownership.
  assert.equal(claude.settings().model, "sonnet");
});

test("a delayed poll id() returning an earlier session does not roll back a newer session switch", async () => {
  let idCalls = 0;
  let releaseOldPollId;
  const claude = await session({
    idHook: async (cur) => {
      idCalls++;
      // Call 1: initial s1 poll; Call 2: next poll on s1 (hangs capturing "s1").
      if (idCalls === 2) {
        const captured = cur;
        await new Promise((resolve) => (releaseOldPollId = resolve));
        return captured;
      }
      return cur;
    },
  });
  await claude.poll();
  // Start a poll on s1 whose id() hangs.
  const oldPoll = claude.poll();
  await new Promise((resolve) => setTimeout(resolve, 5));
  // Switch to s2 and start turn t2 before the old poll's id() resolves.
  claude.switchSession("s2");
  await claude.fire("turn.start", { text: "user on s2", turnId: "t2" });
  // Release old poll's stale "s1" id: must be discarded, never resetting t2.
  releaseOldPollId();
  await oldPoll;
  claude.send("m1", 1, {}, "s2");
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "t2 on s2 stays active despite stale s1 poll id");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t2" });
  await claude.poll();
  assert.deepEqual(claude.submitted.map((p) => [p.sessionId, p.text]), [["s2", "words of m1"]]);
});

test("a stale turn.complete from an earlier session does not unlock a newer session's stall", async () => {
  const claude = await session({ surfaces: ["desktop"] });
  await claude.poll();
  // s1 starts t1, then switches to s2 before t1 completes.
  await claude.fire("turn.start", { text: "old turn", turnId: "t1" });
  claude.switchSession("s2");
  await claude.poll();
  // s2 submits m1 which hangs and stalls; m2 waits.
  claude.send("m1", 1, {}, "s2");
  claude.send("m2", 2, {}, "s2");
  await claude.poll();
  const stalledCheckInAt = claude.checkIn("s2").at;
  await claude.advance(15_000);
  // Stale complete(t1) arrives on s2: must NOT unlock m1 or resume check-ins.
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  for (let i = 0; i < 6; i++) await claude.poll();
  assert.equal(claude.submitted.length, 1, "m2 must not submit when stale t1 completes");
  assert.equal(claude.checkIn("s2").at, stalledCheckInAt, "s2 remains stalled after stale t1 complete");
});

test("PreModelSwitch refuses across a session switch even before the next poll runs", async () => {
  let releaseModel;
  const claude = await session({
    commandHook: ({ command }) =>
      command === "model" ? new Promise((resolve) => (releaseModel = resolve)) : Promise.resolve(),
  });
  await claude.poll();
  claude.send("m1", 1, { model: "sonnet" }, "s1");
  await claude.poll();
  // Switch to s2 WITHOUT calling poll() first; a user model switch on s2 must ask.
  claude.switchSession("s2");
  await assert.rejects(
    claude.fire("classic.PreModelSwitch", { requested_model: "opus" }).then((answer) => {
      if (answer.permissionDecision !== "allow") throw new Error("asks");
    }),
  );
  // Even with the same model name ("sonnet"), session id mismatch must still ask.
  await assert.rejects(
    claude.fire("classic.PreModelSwitch", { requested_model: "sonnet" }).then((answer) => {
      if (answer.permissionDecision !== "allow") throw new Error("asks");
    }),
  );
  releaseModel();
  await new Promise((resolve) => setTimeout(resolve, 25));
});

test("a delayed putBack settings read from an earlier session does not overwrite a newer session's settings", async () => {
  let settingsReads = 0;
  let releaseStalePutBackRead;
  const claude = await session({
    readHook: async (file, text) => {
      if (file.endsWith("settings.json")) {
        settingsReads++;
        // Read 1: before snapshot on s1; Read 2: putBack's readSettings on s1 (hang with old content).
        if (settingsReads === 2) {
          await new Promise((resolve) => (releaseStalePutBackRead = resolve));
          return text;
        }
      }
      return text;
    },
  });
  await claude.poll();
  claude.send("m1", 1, { effort: "low" }, "s1");
  await claude.poll();
  assert.ok(releaseStalePutBackRead, "s1 putBack read is suspended");
  // Switch to s2, poll, and set effortLevel="high" on s2 (e.g. person ran /effort high).
  claude.switchSession("s2");
  await claude.poll();
  const s2Settings = claude.settings();
  s2Settings.modelSettings["claude-opus-5-5"].effortLevel = "high";
  claude.writeSettings(s2Settings);
  // Release s1's stale putBack read: must NOT overwrite s2's effortLevel="high".
  releaseStalePutBackRead();
  await new Promise((resolve) => setTimeout(resolve, 25));
  assert.equal(claude.settings().modelSettings["claude-opus-5-5"].effortLevel, "high");
});

test("a same-session poll beating a delayed turn.complete id() does not drop turn.complete", async () => {
  let delayNextId = false;
  let releaseCompleteId;
  const claude = await session({
    idHook: async (cur) => {
      if (delayNextId) {
        delayNextId = false;
        await new Promise((resolve) => (releaseCompleteId = resolve));
      }
      return cur;
    },
  });
  await claude.poll();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  // Delay turn.complete's id() lookup and let a normal same-session poll finish first.
  delayNextId = true;
  const completing = claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await new Promise((resolve) => setTimeout(resolve, 5));
  await claude.poll();
  releaseCompleteId();
  await completing;
  claude.send("m1", 1);
  await claude.poll();
  assert.deepEqual(claude.submitted.map((p) => p.text), ["words of m1"]);
});

test("a same-session poll beating a delayed turn.start id() does not drop turn.start or submit early", async () => {
  let delayNextId = false;
  let releaseStartId;
  const claude = await session({
    idHook: async (cur) => {
      if (delayNextId) {
        delayNextId = false;
        await new Promise((resolve) => (releaseStartId = resolve));
      }
      return cur;
    },
  });
  await claude.poll();
  // Delay turn.start's id() lookup; send m1 and poll while turn.start is still resolving.
  delayNextId = true;
  const starting = claude.fire("turn.start", { text: "typed", turnId: "t1" });
  await new Promise((resolve) => setTimeout(resolve, 5));
  claude.send("m1", 1);
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "m1 must not submit while turn.start is still resolving");
  releaseStartId();
  await starting;
  await claude.poll();
  assert.equal(claude.submitted.length, 0, "m1 must still wait while t1 runs");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.deepEqual(claude.submitted.map((p) => p.text), ["words of m1"]);
});

test("a turn.start whose id() spans a session switch still marks its turnId stale for later turn.complete", async () => {
  let delayNextId = false;
  let releaseStartId;
  const claude = await session({
    surfaces: ["desktop"],
    idHook: async (cur) => {
      if (delayNextId) {
        delayNextId = false;
        const captured = cur;
        await new Promise((resolve) => (releaseStartId = resolve));
        return captured;
      }
      return cur;
    },
  });
  await claude.poll();
  delayNextId = true;
  const oldStart = claude.fire("turn.start", { text: "old", turnId: "t1" });
  await new Promise((resolve) => setTimeout(resolve, 5));
  claude.switchSession("s2");
  await claude.poll();
  releaseStartId();
  await oldStart;
  // s2 submits m1 which stalls, m2 waits; stale turn.complete(t1) must NOT unlock s2.
  claude.send("m1", 1, {}, "s2");
  claude.send("m2", 2, {}, "s2");
  await claude.poll();
  const s2At = claude.checkIn("s2").at;
  await claude.advance(15_000);
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  for (let i = 0; i < 6; i++) await claude.poll();
  assert.equal(claude.submitted.length, 1, "stale t1 complete must not unlock m2");
  assert.equal(claude.checkIn("s2").at, s2At, "s2 stays stalled");
});

test("a turn.start whose id() rejects after a session switch does not mark the new session active", async () => {
  let rejectNextId = false;
  let rejectStartId;
  const claude = await session({
    idHook: async (cur) => {
      if (rejectNextId) {
        rejectNextId = false;
        await new Promise((_, reject) => (rejectStartId = reject));
      }
      return cur;
    },
  });
  await claude.poll();
  rejectNextId = true;
  const oldStart = claude.fire("turn.start", { text: "old", turnId: "t1" });
  await new Promise((resolve) => setTimeout(resolve, 5));
  claude.switchSession("s2");
  await claude.poll();
  rejectStartId(new Error("id failed"));
  await oldStart;
  claude.send("m1", 1, {}, "s2");
  await claude.poll();
  assert.deepEqual(claude.submitted.map((p) => [p.sessionId, p.text]), [["s2", "words of m1"]]);
});
