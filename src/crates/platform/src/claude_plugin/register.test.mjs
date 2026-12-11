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
async function session({ surfaces = ["terminal"] } = {}) {
  const channel = fs.mkdtempSync(path.join(os.tmpdir(), "claude-channel-"));
  const hooks = new Map();
  const submitted = [];
  // Claude Code's commands, run in order; /model and /effort save the
  // person's choice to the settings, as Claude Code 2.1.341 does.
  const ran = [];
  const config = fs.mkdtempSync(path.join(os.tmpdir(), "claude-config-"));
  const settings = path.join(config, "settings.json");
  fs.writeFileSync(settings, JSON.stringify({ model: "opus", modelSettings: { "claude-opus-5-5": { autoCompactWindow: 1 } } }));
  let clock = 1_000;
  let tick;
  const $ = {
    session: { version: async () => ({ version: "2.1.331" }), id: async () => "s1", surfaces: async () => surfaces },
    clock: {
      now: async () => clock++,
      every: (_ms, fn) => {
        tick = fn;
      },
      after: () => ({ cancel() {} }),
    },
    fs: {
      exists: async (file) => fs.existsSync(file),
      read: async (file) => fs.readFileSync(file, "utf8"),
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
        const answer = new Promise((resolve) => (settle = resolve));
        submitted.push({ ...args, settle });
        return answer;
      },
    },
  };
  (await plugin(channel))((name, hook) => hooks.set(name, hook));
  const fire = (name, e) => hooks.get(name)($, e, async () => ({}));
  await fire("session.start", {});
  const prompts = path.join(channel, "prompts", "s1");
  fs.mkdirSync(prompts, { recursive: true });
  return {
    submitted,
    ran,
    channel,
    settings: () => JSON.parse(fs.readFileSync(settings, "utf8")),
    fire,
    /** One poll of the channel folder, run to its end. */
    async poll() {
      tick();
      await new Promise((resolve) => setTimeout(resolve, 20));
    },
    send(id, at, more = {}) {
      fs.writeFileSync(
        path.join(prompts, `${id}.json`),
        JSON.stringify({ id, text: `words of ${id}`, at, expiresAt: Date.now() + 3_600_000, ...more }),
      );
    },
    withdraw(id) {
      fs.writeFileSync(path.join(prompts, `${id}.cancel`), "{}");
    },
    state(id) {
      return JSON.parse(fs.readFileSync(path.join(prompts, `${id}.json`), "utf8"));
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
