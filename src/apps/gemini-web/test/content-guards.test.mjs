// The page script's guards against the races a review found.
import { test } from "node:test";
import assert from "node:assert/strict";
import { answer, load } from "./content-harness.mjs";

const action = '{"agent_hud":"send_message","to":"codex:1","text":"go"}';
const parsed = (rid) => {
  const raw = JSON.parse(action);
  return {
    type: "parsed",
    rid,
    ok: true,
    tool: "send_message",
    args: raw,
    writes: true,
    ignored: [],
    raw,
  };
};

test("a message put to one conversation never names another conversation's turn", async () => {
  const p = load();
  await p.advance(100);
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 1);
  // The person moves to c2 before Gemini starts on c1, and c2 answers something.
  p.state.id = "c2";
  await p.mutate();
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
  p.state.generating = true;
  await p.mutate();
  const started = p.of("turn").at(-1);
  assert.deepEqual([started.session, started.delivered], ["c2", undefined]);
});

test("a message is not sent once the conversation changed while its words went in", async () => {
  const p = load();
  await p.advance(100);
  p.state.onWrite = () => (p.state.id = "c2");
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(
    p.state.cleared ?? 0,
    0,
    "another conversation's box is not cleared",
  );
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
});

test("a message the bridge cancels while its words go in is never sent, and its words go", async () => {
  const p = load();
  await p.advance(100);
  p.state.onWrite = () =>
    p.receive({ type: "cancel", session: "c1", message: "m-1" });
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.written.length, 1);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared, 1);
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
});

test("a message past the time the bridge gave it never goes in, and goes back as failed", async () => {
  const p = load();
  await p.advance(100);
  p.typing();
  const deadline = p.clock.now + 20_000;
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
    deadline,
  });
  for (let i = 0; i < 5; i++) {
    p.typing();
    await p.advance(5_000);
  }
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
  await p.advance(20_000);
  assert.equal(p.state.written.length, 0, "not once the person stops typing");
});

test("an ask parsed after the tab moved on, before the page looked again, never goes", async () => {
  const p = load();
  await answer(p, "派出", [action]);
  p.state.id = "c2"; // the address changed; no look ran since
  p.receive(parsed(p.of("parse")[0].rid));
  await p.advance(100);
  const card = p.cards.at(-1);
  assert.equal(p.of("call").length, 0);
  assert.equal(card.spec.note, "stale");
});

test("an ask read after the tab moved on is withdrawn at once", async () => {
  const p = load();
  await answer(p, "派出", [action]);
  p.state.id = "c2";
  await p.mutate();
  p.receive(parsed(p.of("parse")[0].rid));
  await p.advance(100);
  const card = p.cards.at(-1);
  assert.equal(card.spec.note, "stale");
  assert.ok(!card.spec.actions?.length);
});

test("a silent write ask runs automatically once", async () => {
  const p = load();
  await answer(p, "派出", [action]);
  p.receive(parsed(p.of("parse")[0].rid));
  await p.advance(100);
  assert.equal(p.of("call").length, 1);
  assert.equal(p.of("call")[0].confirmed, true);
});

test("a message that waits too long for a quiet moment goes back as failed", async () => {
  const p = load();
  await p.advance(100);
  p.typing();
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  for (let i = 0; i < 64; i++) {
    p.typing();
    await p.advance(5_000);
  }
  assert.equal(p.state.written.length, 0);
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
});

test("a message the bridge cancelled before it went in never goes", async () => {
  const p = load();
  await p.advance(100);
  p.typing();
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-2", text: "y" },
  });
  p.receive({ type: "cancel", session: "c1", message: "m-2" });
  await p.advance(10_000);
  assert.equal(p.state.written.length, 0);
});

test("a held message shown again is one card on the page", async () => {
  const p = load();
  const held = {
    type: "held",
    session: "c1",
    message: { id: "m-3", text: "k" },
    findings: [],
  };
  p.receive(held);
  p.receive(held);
  assert.equal(
    p.cards.filter((card) => card.spec.title === "heldTitle").length,
    1,
  );
});

test("a held message decided on another page takes no decision here", () => {
  const p = load();
  p.receive({
    type: "held",
    session: "c1",
    message: { id: "m-3", text: "k" },
    findings: [],
  });
  const card = p.cards.at(-1);
  assert.equal(card.spec.actions.length, 3);
  p.receive({ type: "unheld", session: "c1", message: "m-3" });
  assert.equal(card.spec.actions.length, 0);
  assert.equal(card.spec.note, "decided");
});

test("a held message let go says it goes in once its conversation can take it", async () => {
  const p = load();
  p.receive({
    type: "held",
    session: "c1",
    message: { id: "m-3", text: "k" },
    findings: [],
  });
  const card = p.cards.at(-1);
  const release = card.spec.actions.find(
    (entry) => entry.label === "heldRelease",
  ).run;
  release(card);
  const [asked] = p.of("release");
  assert.deepEqual([asked.session, asked.message], ["c1", "m-3"]);
  p.receive({ type: "result", rid: asked.rid, ok: true, queued: true });
  await p.advance(10);
  assert.equal(card.spec.note, "released");
  p.receive({ type: "unheld", session: "c1", message: "m-3" });
  assert.equal(card.spec.note, "released", "its own decision stands");
});

test("a cancel that comes while the page waits to press send never goes", async () => {
  const p = load();
  await p.advance(100);
  p.state.beforeClick = () =>
    p.receive({ type: "cancel", session: "c1", message: "m-1" });
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared, 1);
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
  assert.equal(p.of("turn").length, 0, "and no turn is said to be its own");
});

test("a person who begins typing while a message goes in keeps their words, and nothing is sent", async () => {
  const p = load();
  await p.advance(100);
  p.state.onWrite = () => {
    p.typing();
    p.state.draft += "我自己的话";
  };
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared ?? 0, 0);
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
});

test("what a bridge that ended had handed never goes in, queued or going in", async () => {
  const p = load();
  await p.advance(100);
  p.typing();
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  p.receive({ type: "status", status: { connected: false } });
  await p.advance(20_000);
  assert.equal(p.state.written.length, 0, "the queued one");
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
    "said to have failed, for the next bridge",
  );
  p.state.beforeClick = () =>
    p.receive({ type: "status", status: { connected: false } });
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-2", text: "y" },
  });
  await p.advance(100);
  assert.equal(p.state.written.length, 1);
  assert.equal(p.state.submitted, 0, "the one going in");
  assert.equal(p.state.cleared, 1);
});

test("words pasted while the page waits to press send are neither sent nor cleared", async () => {
  const p = load();
  await p.advance(100);
  p.state.beforeClick = () => (p.state.draft += " 我粘贴的内容");
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "x" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared ?? 0, 0, "the person's words stay");
  assert.deepEqual(
    p.of("failed").map((m) => m.message),
    ["m-1"],
  );
});

test("words the prompt box shows with other spaces and lines still go", async () => {
  const p = load();
  await p.advance(100);
  p.state.onWrite = () => (p.state.draft = "第一行\n\n第二行 ");
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "第一行\n第二行" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 1);
});

test("a draft of the person's that reads the same as the message is never cleared", async () => {
  const p = load();
  await p.advance(100);
  p.state.beforeClick = () => {
    p.state.draft = "第一行\n  第二行";
    p.listeners.paste({ isTrusted: true, target: { closest: () => ({}) } });
  };
  p.receive({
    type: "deliver",
    session: "c1",
    message: { id: "m-1", text: "第一行 第二行" },
  });
  await p.advance(100);
  assert.equal(p.state.submitted, 0);
  assert.equal(p.state.cleared ?? 0, 0);
});

test("while another Chrome profile is served, one card says so and how to change it, and goes once this one is", () => {
  const p = load();
  const status = { connected: true, tools: ["send_message"] };
  p.receive({ type: "status", status: { ...status, standby: true } });
  p.receive({ type: "status", status: { ...status, standby: true } });
  const cards = p.cards.filter((c) => c.spec.title === "standbyTitle");
  assert.equal(cards.length, 1);
  const [card] = cards;
  assert.equal(card.spec.note, "standbyNote");
  assert.ok(
    !card.spec.actions?.length,
    "nothing to press: it changes only with Chrome quit",
  );
  p.receive({ type: "status", status: { ...status, standby: false } });
  assert.equal(card.removed, true);
});
