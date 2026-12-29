// Loaded only in the disposable Harness home made by agent-hud.test.mjs.
// Use the real registry, sessions and channel files. Keep the entire prompt
// boundary here: a fixture message must never reach an actual model.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { zstdDecompressSync } from "node:zlib";
import { start, CHANNEL_VERSION } from "./agent-hud.mjs";

export const name = "hud-harness-test";
export const inject = ["agents", "workspaceRegistry", "sessionController"];

export function apply(ctx, config) {
  const result = (value) => {
    fs.writeFileSync(config.result + ".tmp", JSON.stringify(value));
    fs.renameSync(config.result + ".tmp", config.result);
  };
  setImmediate(() => {
    check(ctx, path.dirname(config.result)).then(
      () => result({ passed: true }),
      (error) => result({ error: String(error.stack ?? error) }),
    );
  });
}

async function check(ctx, home) {
  const registry = ctx.get("workspaceRegistry");
  const controller = ctx.get("sessionController");
  const main = process.cwd();
  const other = path.join(home, "secondary");
  const workspace = await registry.create(main, "Fixture");
  if (registry.environments) {
    await registry.environments.setResources(
      workspace.defaultEnvironmentId,
      [main, other].map((dir) => ({ kind: "dir", path: dir })),
    );
  }
  const prompts = [];
  const local = {
    workspaceRegistry: registry,
    sessionController: {
      create: (input) => controller.create(input),
      prompt: async ({ sessionId }) => {
        prompts.push(sessionId);
        return { accepted: true };
      },
    },
  };
  const channel = path.join(home, "channel");
  const plugin = start(
    { agents: ctx.agents, on() {}, get: (key) => local[key] },
    channel,
    { host: process.pid, promptPollMs: 60_000 },
  );
  const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
  const request = async (id, options) => {
    const dir = options.cwd
      ? path.join(channel, "starts", String(process.pid))
      : path.join(channel, "prompts", options.sessionId);
    const file = path.join(dir, id + ".json");
    const at = Date.now();
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(file, JSON.stringify({ id, text: "fixture", at, expiresAt: at + 15_000, ...options }));
    for (let i = 0; i < 200; i++) {
      plugin.tick();
      const answer = read(file);
      assert.equal(answer.refused, undefined);
      if (answer.startedAt) return answer.sessionId;
      await delay(40);
    }
    assert.fail("Harness did not acknowledge " + id);
  };
  try {
    const link = path.join(home, "main-alias");
    fs.symlinkSync(main, link, "junction");
    const first = await request("first", { cwd: link });
    assert.ok(first);
    if (controller.rename) {
      const title = "HUD 续聊";
      assert.equal((await controller.rename({ sessionId: first, title })).title, title);
    }
    await request("again", { sessionId: first });
    const second = await request("other", { cwd: other });
    assert.ok(second && second !== first);
    plugin.tick();
    assert.deepEqual(prompts, [first, first, second]);
    assert.deepEqual(Array.from(workspace.sessionIds), [first]);
    const sessions = path.join(home, ".dsh", "sessions");
    const files = fs.globSync("**/session.*.jsonl.zstd", { cwd: sessions });
    const headers = files.map((file) =>
      JSON.parse(zstdDecompressSync(fs.readFileSync(path.join(sessions, file))).toString().split("\n")[0]),
    );
    assert.equal(headers.length, 2);
    for (const [id, cwd] of [[first, main], [second, other]]) {
      const saved = headers.find((h) => h.id === id)?.cwd;
      assert.ok(saved, `Missing Harness session header for ${id}`);
      assert.equal(path.relative(fs.realpathSync.native(saved), fs.realpathSync.native(cwd)), "");
      const seen = read(path.join(channel, "sessions", id + ".json"));
      assert.equal(seen.host, process.pid);
      assert.equal(seen.channelVersion, CHANNEL_VERSION);
    }
  } finally {
    plugin.stop();
  }
}
