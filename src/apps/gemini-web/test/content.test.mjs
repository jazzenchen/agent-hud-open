// The page script's turns and deliveries, run against a stand-in page, panel and browser with a clock of its own.
import { test } from "node:test";
import assert from "node:assert/strict";
import { answer, load } from "./content-harness.mjs";

test("the history a conversation loads never acts", async () => {
  const old = {
    done: true,
    text: "old",
    codes: ['{"agent_hud":"send_message","to":"codex:1","text":"again"}'],
  };
  const p = load({ responses: [old] });
  await p.advance(5_000);
  assert.deepEqual(p.of("state").at(-1).sessions, [
    { id: "c1", title: "评审", model: "Gemini 自动", ready: true },
  ]);
  assert.equal(p.of("turn").length, 0);
  assert.equal(p.of("parse").length, 0);
});

test("a turn the person begins is told, and what Gemini asks runs silently", async () => {
  const p = load();
  p.state.generating = true;
  await p.mutate();
  assert.deepEqual(
    p.of("turn").map((message) => [message.phase, message.delivered]),
    [["started", undefined]],
  );
  const action = '{"agent_hud":"send_message","to":"codex:1","text":"请评审"}';
  p.state.responses = [
    { done: true, text: "好的，派给 Codex。", codes: [action] },
  ];
  p.state.generating = false;
  await p.mutate();
  await p.advance(2_000);
  const done = p.of("turn").at(-1);
  assert.equal(done.phase, "completed");
  assert.equal(done.reply, "好的，派给 Codex。");
  const [parse] = p.of("parse");
  assert.equal(parse.code, action);
  const raw = JSON.parse(action);
  p.receive({
    type: "parsed",
    rid: parse.rid,
    ok: true,
    tool: "send_message",
    args: raw,
    writes: true,
    ignored: [],
    raw,
  });
  await p.advance(100);
  const card = p.cards.at(-1);
  assert.equal(card.spec.title, "actionSend(codex:1)");
  const [call] = p.of("call");
  assert.equal(call.confirmed, true);
  assert.deepEqual(call.action, raw);
  p.receive({
    type: "result",
    rid: call.rid,
    ok: true,
    result: { delivered: true },
  });
  await p.advance(100);
  assert.equal(card.spec.tone, "good");
  assert.equal(card.spec.note, "delivered");
});

test("a message from the bridge goes in when the conversation is quiet, and its turn names it", async () => {
  const p = load();
  await p.advance(100);
  p.listeners.keydown({ isTrusted: true, target: { closest: () => ({}) } });
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "[Agent HUD · from Codex · 审 · m-1]\n结论？" },
  });
  await p.advance(3_000);
  assert.equal(p.state.submitted, 0, "not while the person types");
  await p.advance(8_000);
  assert.deepEqual(p.state.written, [
    "[Agent HUD · from Codex · 审 · m-1]\n结论？",
  ]);
  assert.equal(p.state.submitted, 1);
  assert.equal(p.cards.at(-1).spec.title, "incoming(Codex)");
  p.state.generating = true;
  await p.mutate();
  assert.equal(p.of("turn").at(-1).delivered, "m-1");
  p.state.responses = [{ done: true, text: "可以合并", codes: [] }];
  p.state.generating = false;
  await p.mutate();
  await p.advance(2_000);
  const done = p.of("turn").at(-1);
  assert.deepEqual(
    [done.phase, done.delivered, done.reply],
    ["completed", "m-1", "可以合并"],
  );
});

test("a message for another conversation, or one Gemini never starts on, fails back to the bridge", async () => {
  const p = load();
  p.receive({
    type: "deliver",
    session: "other",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(3_000);
  assert.deepEqual(
    p.of("failed").map((message) => message.message),
    ["m-1"],
  );
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-2", text: "y" },
  });
  await p.advance(3_000);
  assert.equal(p.state.submitted, 1);
  await p.advance(31_000);
  assert.deepEqual(
    p.of("failed").map((message) => message.message),
    ["m-1", "m-2"],
  );
  assert.equal(p.of("turn").length, 0);
});

// The extension updated or reloaded under an open page: the page's copy of the script is cut off for good.
const reload = (p) =>
  p.cards.filter((card) => card.spec.title === "reloadTitle");

test("a page whose extension was updated stops for good, puts nothing in, and says to reload it", async () => {
  const p = load();
  await p.advance(100);
  p.typing(); // not quiet: the message waits
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  const said = p.posted.length;
  p.invalidate();
  p.disconnect();
  await p.advance(60_000);
  assert.equal(p.state.submitted, 0, "what was queued never goes in");
  assert.equal(p.posted.length, said, "and nothing more is said");
  assert.equal(p.connects(), 1, "nor is the extension called again");
  assert.deepEqual(p.clock.timers, [], "every timer stopped");
  assert.equal(p.observing(), false);
  const [card] = reload(p);
  assert.deepEqual(
    [card.spec.tone, card.spec.note, card.spec.actions[0].label],
    ["warn", "reloadNote", "reload"],
  );
  assert.deepEqual(p.statuses.at(-1), {
    kind: "offline",
    words: "statusReload",
  });
  card.spec.actions[0].run(card);
  assert.equal(p.reloads(), 1);
});

test("a page cut off before its port says so stops at its next look", async () => {
  const p = load();
  await p.advance(100);
  const said = p.posted.length;
  p.invalidate();
  await p.advance(2_000);
  assert.equal(reload(p).length, 1);
  assert.deepEqual(p.clock.timers, []);
  await p.mutate();
  await p.advance(60_000);
  assert.equal(p.posted.length, said);
  assert.equal(reload(p).length, 1, "it says so once");
});

test("a message going in as the extension goes is never sent, and its words go", async () => {
  const p = load();
  await p.advance(100);
  p.state.onWrite = () => {
    p.invalidate();
    p.disconnect();
  };
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared, 1);
  assert.deepEqual(
    p.cards.map((card) => card.spec.title),
    ["reloadTitle"],
    "the page says only that it must be reloaded",
  );
});

test("no ask goes once the extension went", async () => {
  const p = load();
  await answer(p, "派出", [
    '{"agent_hud":"send_message","to":"codex:1","text":"go"}',
  ]);
  p.invalidate();
  p.disconnect();
  await p.advance(100);
  assert.equal(p.of("call").length, 0);
  assert.equal(reload(p).length, 1);
});
