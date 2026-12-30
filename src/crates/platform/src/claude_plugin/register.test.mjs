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
async function session({ surfaces = ["terminal"], version = "2.1.346", app, waits = false, prompt: current = waits ? undefined : "p1" } = {}) {
  const channel = fs.mkdtempSync(path.join(os.tmpdir(), "claude-channel-"));
  const hooks = new Map();
  const submitted = [];
  const aborted = [];
  // Claude Code's commands, run in order; /model and /effort save the
  // person's choice to the settings, as Claude Code 2.1.341 does.
  const ran = [];
  const config = fs.mkdtempSync(path.join(os.tmpdir(), "claude-config-"));
  const settings = path.join(config, "settings.json");
  fs.writeFileSync(settings, JSON.stringify({ model: "opus", modelSettings: { "claude-opus-5-5": { autoCompactWindow: 1 } } }));
  let clock = 1_000;
  let tick;
  // The clocks the plugin set and has not cancelled, to run one out.
  const clocks = [];
  const $ = {
    turn: { abort: async ({ turnId }) => { aborted.push(turnId); } },
    session: {
      version: async () => ({ version }),
      id: async () => "s1",
      surfaces: async () => surfaces,
      // The prompt the session is on, as its log and its hooks name it.
      info: async () => ({ transcriptPath: "", promptId: current }),
    },
    clock: {
      now: async () => clock++,
      every: (_ms, fn) => {
        tick = fn;
      },
      after: (ms, fn) => {
        const set = { ms, fn };
        clocks.push(set);
        return {
          cancel() {
            const at = clocks.indexOf(set);
            if (at >= 0) clocks.splice(at, 1);
          },
        };
      },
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
    env: { get: async (name) => ({ CLAUDE_CONFIG_DIR: config, CLAUDE_CODE_AWAIT_FIRST_MESSAGE: waits ? "1" : undefined })[name] },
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
    // The Claude app's session tools, in a session it runs (`app`).
    mcp: {
      call: async (server, tool, args) => {
        if (!app || server !== "ccd_session_mgmt") throw new Error(`No MCP server named ${server}`);
        const { text, isError = false } = await app(tool, args);
        return { content: [{ type: "text", text }], isError };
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
    aborted,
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
    /** A steer, as `ClaudeChannel::leave_steer` leaves it. */
    steer(id, at, more = {}) {
      this.send(id, at, { expiresAt: Date.now() + 8_000, asUser: true, mode: "steer", ...more });
    },
    checkIn() {
      return JSON.parse(fs.readFileSync(path.join(channel, "sessions", "s1.json"), "utf8"));
    },
    /** Runs out every clock the plugin set for `ms` and still waits on. */
    runOut(ms) {
      const due = clocks.filter((set) => set.ms === ms);
      for (const set of due) clocks.splice(clocks.indexOf(set), 1);
      for (const set of due) set.fn();
    },
    waitsOn(ms) {
      return clocks.filter((set) => set.ms === ms).length;
    },
    /** A session to archive or restore, as `ClaudeChannel::ask_archive` leaves it. */
    archive(id, request) {
      const file = path.join(channel, "archives", "s1", `${id}.json`);
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, JSON.stringify({ at: 1, expiresAt: Date.now() + 5_000, ...request }));
      return () => JSON.parse(fs.readFileSync(file, "utf8"));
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

test("two messages within a millisecond go in by arrival time before request id", async () => {
  const claude = await session();
  claude.send("z", 1, { subMsNanos: 100_000 });
  claude.send("a", 1, { subMsNanos: 200_000 });
  await claude.poll();
  assert.deepEqual(claude.submitted.map(({ text }) => text), ["words of z"]);
  assert.equal(claude.state("a").takenAt, undefined);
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

test("a message whose turn never begins stops the check-ins until a turn does", async () => {
  const claude = await session();
  claude.send("m1", 1);
  claude.send("m2", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 1, "the words are with Claude Code");
  assert.equal(claude.waitsOn(60_000), 1, "and their turn is waited for");
  // Claude Code neither answers nor begins the turn, and the wait runs out.
  claude.runOut(60_000);
  const last = claude.checkIn().at;
  for (let polls = 0; polls < 6; polls++) await claude.poll();
  assert.equal(claude.checkIn().at, last, "no check-in while the turn is stuck");
  assert.equal(claude.state("m1").refused, undefined, "the words stay taken: Claude Code may still run them");
  assert.equal(typeof claude.state("m1").takenAt, "number");
  assert.equal(claude.state("m2").takenAt, undefined, "what came after was never taken");
  claude.withdraw("m2");
  await claude.poll();
  assert.equal(typeof claude.state("m2").cancelledAt, "number", "and can still be withdrawn");
  // The person opens the session and the turn begins: it checks in at once.
  await claude.fire("turn.start", { text: "words of m1", turnId: "t1" });
  await claude.poll();
  assert.ok(claude.checkIn().at > last, "back in reach as soon as a turn begins");
  assert.equal(claude.submitted.length, 1, "nothing went in twice");
});

test("a turn that begins in time leaves the check-ins alone", async () => {
  const claude = await session();
  claude.send("m1", 1);
  await claude.poll();
  // Taking the words is not yet their turn: only the turn ends the wait.
  claude.submitted[0].settle({});
  await claude.poll();
  assert.equal(claude.waitsOn(60_000), 1);
  await claude.fire("turn.start", { text: "words of m1", turnId: "t1" });
  assert.equal(claude.waitsOn(60_000), 0, "the turn began: nothing is waited for");
  const last = claude.checkIn().at;
  for (let polls = 0; polls < 5; polls++) await claude.poll();
  assert.ok(claude.checkIn().at > last);
});

test("a dropped message is not waited for", async () => {
  const claude = await session();
  claude.send("m1", 1);
  await claude.poll();
  claude.submitted[0].settle({ drop: "not taken" });
  await claude.poll();
  assert.equal(claude.waitsOn(60_000), 0);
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

test("a steer goes into the turn in progress, and what waits for that turn goes on waiting", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.send("m1", 1);
  claude.steer("s1", 2);
  claude.steer("s2", 3, { asUser: false });
  await claude.poll();
  assert.deepEqual(
    claude.submitted.map(({ settle, ...prompt }) => prompt),
    [
      { text: "words of s1", asUser: true, wait: false },
      { text: "words of s2", wait: false },
    ],
    "the person's words stay theirs, an agent's keep the plugin's name",
  );
  // Claude Code has them, and takes them in once the tool call under way is done.
  const handed = claude.state("s1");
  assert.equal(typeof handed.takenAt, "number");
  assert.equal(typeof handed.queuedAt, "number");
  assert.equal(handed.steering, "p1");
  assert.equal(handed.startedAt, undefined);
  await claude.poll();
  assert.equal(claude.submitted.length, 2, "each goes in once");
  claude.submitted[0].settle({ text: "words of s1" });
  await claude.poll();
  const went = claude.state("s1");
  assert.equal(went.steeredInto, "p1");
  assert.equal(typeof went.startedAt, "number");
  assert.equal(went.queuedAt, undefined);
  assert.equal(claude.state("m1").takenAt, undefined, "the turn runs on: the message still waits");
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.poll();
  assert.equal(claude.submitted.at(-1).text, "words of m1");
  assert.equal(claude.submitted.at(-1).wait, undefined);
});

test("a steer pinned to an older Claude prompt cannot enter a new main turn", async () => {
  const c = await session({ version: "2.1.353" });
  await c.fire("turn.start", { turnId: "new" });
  await c.fire("turn.complete", { turnId: "old" });
  c.steer("old", 1, { turn: "old" });
  c.steer("current", 2, { turn: "p1" });
  await c.poll();
  assert.equal(c.checkIn().stopTurn, "new");
  assert.match(c.state("old").refused, /changed/);
  assert.deepEqual(c.submitted.map(s => s.text), ["words of current"]);
});

test("a steer with no turn in progress is refused and never queued instead", async () => {
  const claude = await session();
  claude.steer("s1", 1);
  await claude.poll();
  assert.equal(claude.state("s1").refused, "No turn is in progress to steer");
  // A sub-agent's turn is none to steer into.
  await claude.fire("turn.start", { text: "", turnId: "a1", agentId: "agent-1" });
  claude.steer("s2", 2);
  await claude.poll();
  assert.equal(claude.state("s2").refused, "No turn is in progress to steer");
  assert.equal(claude.submitted.length, 0);
  claude.send("m1", 3);
  await claude.poll();
  assert.equal(claude.submitted.length, 1, "the session is idle as before");
});

test("a steer waits for the turn a message is about to begin", async () => {
  const claude = await session();
  claude.send("m1", 1);
  await claude.poll();
  claude.steer("s1", 2);
  await claude.poll();
  assert.equal(claude.state("s1").takenAt, undefined);
  await claude.fire("turn.start", { text: "words of m1", turnId: "t1" });
  await claude.poll();
  assert.equal(claude.submitted.at(-1).text, "words of s1");
  assert.equal(claude.state("s1").steering, "p1");
});

test("a steer that missed the turn's last step names no turn: it began the next one", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.steer("s1", 1);
  await claude.poll();
  await claude.fire("turn.complete", { reason: "answer", turnId: "t1" });
  await claude.fire("turn.start", { text: "words of s1", turnId: "t2" });
  claude.submitted[0].settle({ text: "words of s1" });
  await claude.poll();
  const went = claude.state("s1");
  assert.equal(typeof went.startedAt, "number");
  assert.equal(went.steeredInto, undefined);
  assert.equal(claude.submitted.length, 1);
  claude.send("m1", 2);
  await claude.poll();
  assert.equal(claude.submitted.length, 1, "that turn runs: the next message waits for it");
});

test("a steer Claude Code dropped, as when the person stops the turn, reads refused", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.steer("s1", 1);
  await claude.poll();
  claude.submitted[0].settle({ drop: "the prompt was removed from the queue before it ran" });
  await claude.poll();
  assert.equal(claude.state("s1").refused, "the prompt was removed from the queue before it ran");
  assert.equal(claude.state("s1").startedAt, undefined);
});

test("a steer still waiting as the session ends reads refused, but not over /clear", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.steer("s1", 1);
  await claude.poll();
  await claude.fire("session.end", { reason: "clear", sessionId: "s1" });
  assert.equal(claude.state("s1").refused, undefined);
  await claude.fire("session.end", { reason: "other", sessionId: "s1" });
  assert.equal(claude.state("s1").refused, "The session ended before it read this");
});

test("a steer can be withdrawn until it is taken, and a late one is dropped", async () => {
  const claude = await session();
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  claude.steer("s1", 1);
  claude.withdraw("s1");
  claude.steer("s2", 2, { expiresAt: 1 });
  await claude.poll();
  assert.equal(typeof claude.state("s1").cancelledAt, "number");
  assert.equal(typeof claude.state("s2").expiredAt, "number");
  assert.equal(claude.submitted.length, 0);
});

test("only a Claude Code that takes a prompt into its turn checks in as taking a steer", async () => {
  for (const [version, steers] of [
    ["2.1.332", false],
    ["2.1.333", true],
    ["2.2.0", true],
    ["3.0.0-beta.1", true],
    ["2.0.999", false],
  ]) {
    // In the Claude app too, where a session runs no command.
    const claude = await session({ version, surfaces: ["desktop"] });
    await claude.poll();
    assert.equal(claude.checkIn().steers, steers, version);
    assert.equal(claude.checkIn().channelVersion, 2);
    await claude.fire("turn.start", { text: "typed", turnId: "t1" });
    claude.steer("s1", 1);
    await claude.poll();
    assert.equal(claude.submitted.length, steers ? 1 : 0, version);
    if (!steers) assert.match(claude.state("s1").refused, /takes no words into a turn/);
  }
});

test("a session of the Claude app's asks the app to archive another, and says what it answered", async () => {
  const called = [];
  const claude = await session({
    surfaces: ["desktop"],
    app: (tool, args) => {
      called.push([tool, args]);
      if (tool === "get_session") return { text: "{}" };
      if (args.session_id === "local_busy") return { text: "Session local_busy was not archived: it is still working.", isError: true };
      if (args.session_id === "local_lost") throw new Error("Connection closed");
      return { text: `${tool} ${args.session_id}` };
    },
  });
  await claude.poll();
  assert.equal(claude.checkIn().archives, true);
  assert.deepEqual(called.splice(0), [["get_session", { session_id: "self" }]]);
  const done = claude.archive("a1", { session: "local_a", archived: true });
  const back = claude.archive("a2", { session: "local_b", archived: false });
  const busy = claude.archive("a3", { session: "local_busy", archived: true });
  const lost = claude.archive("a4", { session: "local_lost", archived: true });
  const late = claude.archive("a5", { session: "local_c", archived: true, expiresAt: 1 });
  // A turn that runs here does not hold it up: no words go in.
  await claude.fire("turn.start", { text: "typed", turnId: "t1" });
  await claude.poll();
  await claude.poll();
  assert.deepEqual(called, [
    // Which session and why, and nothing on who approved it.
    ["archive_session", { session_id: "local_a", reason: "Archived in Agent HUD" }],
    ["unarchive_session", { session_id: "local_b" }],
    ["archive_session", { session_id: "local_busy", reason: "Archived in Agent HUD" }],
    ["archive_session", { session_id: "local_lost", reason: "Archived in Agent HUD" }],
  ]);
  assert.deepEqual([done().said, done().isError], ["archive_session local_a", false]);
  assert.equal(back().said, "unarchive_session local_b");
  assert.deepEqual([busy().isError, busy().said.includes("still working")], [true, true]);
  assert.match(lost().failed, /Connection closed/);
  assert.equal(late().takenAt, undefined, "not once it has expired");
  assert.equal(claude.submitted.length, 0);
});

test("a session outside the Claude app does not say it can ask the app", async () => {
  // A terminal's is not even asked; `claude -p` draws nowhere, and is asked a few times.
  for (const [surfaces, most] of [
    [["terminal"], 0],
    [[], 12],
  ]) {
    let looks = 0;
    const claude = await session({
      surfaces,
      app: () => {
        looks++;
        throw new Error("No MCP server named ccd_session_mgmt");
      },
    });
    const asked = claude.archive("a1", { session: "local_a", archived: true });
    for (let look = 0; look < 66; look++) await claude.poll();
    assert.equal(claude.checkIn().archives, false);
    assert.equal(asked().takenAt, undefined);
    assert.equal(looks, most);
  }
});

test("a session the Claude app only holds ready takes nothing until the person writes there", async () => {
  const claude = await session({ surfaces: [], waits: true });
  claude.send("a", 1);
  await claude.poll();
  assert.equal(claude.checkIn().asleep, true);
  assert.equal(claude.submitted.length, 0);
  assert.equal(claude.state("a").takenAt, undefined);
  // The person writes in the app: that turn goes first, and the session says at once that it is awake.
  await claude.fire("turn.start", { turnId: "t1" });
  await claude.poll();
  assert.equal(claude.checkIn().asleep, undefined);
  assert.equal(claude.submitted.length, 0);
  await claude.fire("turn.complete", { turnId: "t1" });
  await claude.poll();
  assert.deepEqual(claude.submitted.map((each) => each.text), ["words of a"]);
});

test("a plugin loaded again in a Claude app session already in use is not asleep", async () => {
  const claude = await session({ surfaces: [], waits: true, prompt: "p1" });
  claude.send("a", 1);
  await claude.poll();
  assert.equal(claude.submitted.length, 1);
});

test("stop pins the main Claude turn and leaves the next message for idle", async () => {
  const c = await session({ version: "2.1.353" });
  await c.fire("turn.start", { turnId: "native" });
  await c.fire("turn.start", { agentId: "sub", turnId: "other" });
  c.send("next", 1);
  c.send("stale", 2, { mode: "stop", turn: "old" });
  c.send("stop", 3, { mode: "stop", turn: "p1" });
  await c.poll();
  assert.equal(c.checkIn().stopTurn, "native");
  assert.ok(c.state("stale").refused);
  assert.deepEqual(c.aborted, ["native"]);
  assert.equal(c.state("stop").stopped, "native");
  assert.equal(c.checkIn().stoppedPrompt, undefined);
  assert.equal(c.submitted.length, 0);
  await c.fire("turn.complete", { turnId: "native", isAborted: true });
  await c.poll();
  assert.equal(c.checkIn().stopTurn, null);
  assert.equal(c.submitted.length, 1);
  assert.equal(c.submitted[0].text, "words of next");
  assert.equal(c.checkIn().stoppedPrompt, "p1");
  await c.fire("turn.start", { turnId: "next" });
  await c.poll();
  assert.equal(c.checkIn().stoppedPrompt, undefined);
});

test("an old Claude client never submits a stop as a prompt", async () => {
  const c = await session();
  await c.fire("turn.start", { turnId: "t1" });
  c.send("stop", 1, { mode: "stop", turn: "t1" });
  await c.poll();
  assert.equal(c.checkIn().stopTurn, undefined);
  assert.ok(c.state("stop").refused);
  assert.deepEqual(c.aborted, []);
  assert.deepEqual(c.submitted, []);
});
