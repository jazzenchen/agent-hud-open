import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { harness, open } from "./bridge-harness.mjs";

test("a message for an open, idle conversation goes to the page once, and its turn keeps the reply", async () => {
  const h = harness();
  h.leave("c1", "m-1", "[Agent HUD · from Codex] 请评审");
  await h.emit(open(false));
  assert.equal(
    readdirSync(join(h.channel, "observers")).length,
    1,
    "the bridge says it holds c1",
  );
  h.running.look();
  assert.equal(
    h.sent.filter((message) => message.type === "deliver").length,
    0,
    "not while the person is busy in it",
  );
  await h.emit(open(true));
  h.running.look();
  h.running.look();
  const delivered = h.sent.filter((message) => message.type === "deliver");
  assert.equal(delivered.length, 1);
  assert.deepEqual(delivered[0].message, {
    id: "m-1",
    text: "[Agent HUD · from Codex] 请评审",
  });
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t1",
    delivered: "m-1",
  });
  assert.equal(h.records()[0].state, "running");
  assert.equal(h.records()[0].delivered, "m-1");
  assert.equal(
    h.records()[0].prompt,
    "[Agent HUD · from Codex] 请评审",
    "Agent HUD tells the turn its message began by the words",
  );
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "completed",
    turn: "t1",
    reply: "可以合并",
  });
  const [done] = h.records();
  assert.equal(done.state, "completed");
  assert.equal(done.message, "可以合并");
  assert.equal(done.title, "评审");
});

test("the person's own turn keeps no words", async () => {
  const h = harness();
  await h.emit(open());
  await h.emit({ type: "turn", session: "c1", phase: "started", turn: "t1" });
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "completed",
    turn: "t1",
    reply: "the answer",
  });
  const [done] = h.records();
  assert.equal(done.state, "completed");
  assert.equal(done.message, undefined);
  assert.equal(
    done.prompt,
    "(the person's own words in Gemini)",
    "a mark, never the person's words, so Agent HUD starts a new chain",
  );
});

test("words that look secret are held until the person lets them go, or drops them", async () => {
  const h = harness();
  // A made-up key, assembled so no credential-shaped words sit in the source.
  h.leave(
    "c1",
    "m-1",
    "api_key = " + ["sk", "proj", "abcdefghijklmnopqrstuvwx"].join("-"),
  );
  await h.emit(open());
  h.running.look();
  const held = h.sent.find((message) => message.type === "held");
  assert.ok(held);
  assert.ok(held.findings.some((finding) => finding.rule === "openai-key"));
  await h.emit({ type: "release", rid: "r1", session: "c1", message: "m-1" });
  assert.deepEqual(h.sent.at(-1), {
    type: "result",
    rid: "r1",
    ok: true,
    queued: true,
  });
  h.running.look();
  assert.equal(h.sent.at(-1).type, "deliver", "it goes on the next look");

  const g = harness();
  g.leave("c1", "m-2", "see .private/keys.txt");
  await g.emit(open());
  g.running.look();
  await g.emit({ type: "discard", rid: "r2", session: "c1", message: "m-2" });
  const [ended] = g.records();
  assert.equal(ended.state, "ended");
  assert.equal(ended.stopReason, "aborted");
  assert.equal(ended.delivered, "m-2");
});

test("a write goes out only once confirmed, with its sender noted while it runs", async () => {
  const h = harness();
  await h.emit(open());
  const send = {
    agent_hud: "send_message",
    reply_to: "m-1",
    text: "ok",
    note: "dropped",
  };
  await h.emit({ type: "call", rid: "r1", session: "c1", action: send });
  assert.equal(h.sent.at(-1).ok, false);
  assert.match(h.sent.at(-1).error, /Not confirmed/);
  assert.equal(h.calls.length, 0);
  await h.emit({
    type: "call",
    rid: "r2",
    session: "c1",
    action: send,
    confirmed: true,
  });
  assert.deepEqual(h.calls, [
    { name: "send_message", args: { reply_to: "m-1", text: "ok" }, notes: 1 },
  ]);
  assert.deepEqual(h.sent.at(-1), {
    type: "result",
    rid: "r2",
    ok: true,
    result: { delivered: true },
    text: '{"delivered":true}',
    ignored: ["note"],
  });
  assert.equal(
    readdirSync(join(h.channel, "calls", String(process.pid))).length,
    0,
    "the note goes after the call",
  );
  await h.emit({
    type: "call",
    rid: "r3",
    session: "c1",
    action: { agent_hud: "list_sessions" },
  });
  assert.equal(h.sent.at(-1).ok, true, "a read needs no confirmation");
  await h.emit({
    type: "call",
    rid: "r4",
    session: "new",
    action: { agent_hud: "list_sessions" },
  });
  assert.equal(h.calls.length, 3);
});

test("a folder the page wrote under ~ reaches Agent HUD as written", async () => {
  const h = harness();
  await h.emit(open());
  const start = { agent_hud: "start_session", client: "codex", text: "go" };
  const folders = ["~/Documents/repo", "~", "~other/x"];
  for (const folder of folders)
    await h.emit({
      type: "call",
      rid: folder,
      session: "c1",
      action: { ...start, folder },
      confirmed: true,
    });
  assert.deepEqual(
    h.calls.map((call) => call.args.folder),
    folders,
    "Agent HUD matches the folder against its start folders as written",
  );
});

test("a message too large for the browser ends its turn as failed, and the bridge goes on", async () => {
  const h = harness({ limit: 500 });
  h.leave("c1", "m-1", "x".repeat(1_000));
  await h.emit(open());
  h.running.look();
  const [ended] = h.records();
  assert.equal(ended.state, "ended");
  assert.equal(ended.stopReason, "error");
  assert.equal(ended.delivered, "m-1");
  h.leave("c1", "m-2", "short");
  // The record of its end stands alone for Agent HUD to read before the next message goes.
  h.clock.now += 10_001;
  h.running.look();
  assert.deepEqual(h.sent.at(-1).message, { id: "m-2", text: "short" });
});

test("a message the page could not put to Gemini ends its turn as failed", async () => {
  const h = harness();
  h.leave("c1", "m-1", "review this");
  await h.emit(open());
  h.running.look();
  await h.emit({ type: "failed", session: "c1", message: "m-1" });
  const [ended] = h.records();
  assert.equal(ended.state, "ended");
  assert.equal(ended.stopReason, "error");
  assert.equal(ended.delivered, "m-1");
});
