// Loaded only in the disposable Harness home made by agent-hud.test.mjs.
// Use the real registry and controllers. All prompts select a local model
// implemented here. The test host has no account or credentials.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { zstdDecompressSync } from "node:zlib";
import { start, CHANNEL_VERSION } from "./agent-hud.mjs";

export const name = "hud-harness-test";
export const inject = ["agents", "workspaceRegistry", "sessionController", "llm", "agentDefaultModel"];

export function apply(ctx, config) {
  const result = (value) => {
    fs.writeFileSync(config.result + ".tmp", JSON.stringify(value));
    fs.renameSync(config.result + ".tmp", config.result);
  };
  setImmediate(() => {
    check(ctx, path.dirname(config.result), config.llm).then(
      () => result({ passed: true }),
      (error) => result({ error: String(error.stack ?? error) }),
    );
  });
}

const model = { provider: "hud-fixture", model: "offline" };

// Harness appends zstd frames. Node 24.18–24.21 can return after the
// first frame, while 24.22.3 reads them all in one call.
function readTurns(file) {
  let data = fs.readFileSync(file);
  const chunks = [];
  while (data.length) {
    const { buffer, engine } = zstdDecompressSync(data, { info: true });
    if (!engine.bytesWritten) throw new Error("Incomplete Harness frame");
    chunks.push(buffer);
    data = data.subarray(engine.bytesWritten);
  }
  return Buffer.concat(chunks).toString().trim().split("\n").map(JSON.parse);
}

// Register through the test version's own LLM API, so Harness offers
// the model to the plugin and writes real turns to the compressed log.
async function register(ctx, module) {
  const { LlmAdapter } = await import(module);
  class Local extends LlmAdapter {
    async listModels(provider) {
      return [{ provider, id: model.model, name: "Offline fixture" }];
    }
    async *stream(options) {
      assert.equal(options.provider, model.provider);
      const followUp = JSON.stringify(options.messages).includes("fixture-again");
      const text = options.purpose ? "Fixture title" : followUp ? "Second reply" : "First reply";
      yield { type: "block-start", index: 0, blockType: "text" };
      yield { type: "text-delta", index: 0, text };
      yield { type: "block-end", index: 0, block: { type: "text", text } };
      yield { type: "usage", usage: { inputTokens: 18, outputTokens: 5 } };
      yield { type: "finish", reason: { kind: "stop" } };
    }
  }
  ctx.get("llm").registerAdapter([model.provider], new Local());
}

async function check(ctx, home, module) {
  await register(ctx, module);
  const defaults = ctx.get("agentDefaultModel");
  const before = defaults.currentSelection();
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
  const channel = path.join(home, "channel");
  const plugin = start(ctx, channel, { host: process.pid, promptPollMs: 60_000 });
  const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
  const request = async (id, options) => {
    const dir = options.cwd
      ? path.join(channel, "starts", String(process.pid))
      : path.join(channel, "prompts", options.sessionId);
    const file = path.join(dir, id + ".json");
    const at = Date.now();
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(file, JSON.stringify({ id, text: "fixture-" + id, at, expiresAt: at + 15_000, ...options }));
    for (let i = 0; i < 200; i++) {
      plugin.tick();
      const answer = read(file);
      assert.equal(answer.refused, undefined);
      if (answer.startedAt) return answer.sessionId;
      await delay(40);
    }
    assert.fail("Harness did not acknowledge " + id);
  };
  const sessions = path.join(home, ".dsh", "sessions");
  const checkTurns = async (id, requests) => {
    for (let i = 0; i < 200; i++) {
      await delay(50);
      const [file] = fs.globSync(`**/${id}/session.*.jsonl.zstd`, { cwd: sessions });
      if (!file) continue;
      let rows;
      try {
        rows = readTurns(path.join(sessions, file));
      } catch {
        // Harness may be appending the next frame.
        continue;
      }
      const ends = rows.filter((row) => row.type === "turn/end");
      if (ends.length < requests.length) continue;
      assert.equal(rows[0].id, id);
      assert.deepEqual(ends.map((row) => row.data.reason.kind), requests.map(() => "completed"));
      const sent = rows.filter((row) => row.type === "user/message" && row.data.source?.kind === "user");
      assert.deepEqual(sent.map((row) => row.data.source.rpcId), requests);
      const replies = rows.filter((row) => row.type === "assistant/message");
      assert.deepEqual(
        replies.map((row) => row.data.message.content.map((part) => part.text).join("")),
        ["First reply", "Second reply"].slice(0, requests.length),
      );
      return rows[0];
    }
    assert.fail("Missing Harness turn for " + requests.at(-1));
  };
  try {
    const link = path.join(home, "main-alias");
    fs.symlinkSync(main, link, "junction");
    const first = await request("first", { cwd: link, model });
    assert.ok(first);
    await checkTurns(first, ["first"]);
    if (controller.rename) {
      const title = "HUD 续聊";
      assert.equal((await controller.rename({ sessionId: first, title })).title, title);
    }
    await request("again", { sessionId: first });
    const original = await checkTurns(first, ["first", "again"]);
    const second = await request("other", { cwd: other, model });
    assert.ok(second && second !== first);
    const separate = await checkTurns(second, ["other"]);
    plugin.tick();
    assert.deepEqual(defaults.currentSelection(), before);
    const host = read(path.join(channel, "hosts", process.pid + ".json"));
    const group = host.models.groups.find((entry) => entry.id === model.provider);
    assert.ok(group?.models.some((entry) => entry.id === model.model));
    assert.deepEqual(Array.from(workspace.sessionIds), [first]);
    assert.equal(fs.globSync("**/session.*.jsonl.zstd", { cwd: sessions }).length, 2);
    for (const [{ id, cwd: saved }, cwd] of [[original, main], [separate, other]]) {
      assert.equal(path.relative(fs.realpathSync.native(saved), fs.realpathSync.native(cwd)), "");
      const seen = read(path.join(channel, "sessions", id + ".json"));
      assert.equal(seen.host, process.pid);
      assert.equal(seen.channelVersion, CHANNEL_VERSION);
    }
  } finally {
    plugin.stop();
  }
}
