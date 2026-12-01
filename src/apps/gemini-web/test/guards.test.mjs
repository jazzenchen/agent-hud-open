// The bridge's guards against the races a review found.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pending } from "../bridge/pending.mjs";
import { harness, open } from "./bridge-harness.mjs";

const settle = async () => {
  for (let i = 0; i < 10; i++) await new Promise(setImmediate);
};
const send = (to, text = "same") => ({ agent_hud: "send_message", to, text });
const two = {
  type: "state",
  sessions: [
    { id: "c1", ready: true },
    { id: "c2", ready: true },
  ],
};
const of = (h, type) => h.sent.filter((message) => message.type === type);

test("a call whose sender could not be noted never goes", async () => {
  const h = harness({ box: (box) => ({ ...box, calling: () => false }) });
  await h.emit(open());
  const action = send("codex:1");
  await h.emit({
    type: "call",
    rid: "r1",
    session: "c1",
    action,
    confirmed: true,
  });
  assert.equal(h.calls.length, 0);
  assert.match(h.sent.at(-1).error, /could not be noted/);
});

test("calls go one at a time, so the only note standing is the running call's", async () => {
  let release;
  const gate = new Promise((resolve) => (release = resolve));
  const h = harness({
    call: async () => {
      await gate;
      return { error: false, value: { delivered: true }, text: "" };
    },
  });
  await h.emit(two);
  const same = send("codex:1");
  await h.emit({
    type: "call",
    rid: "a",
    session: "c1",
    action: same,
    confirmed: true,
  });
  await h.emit({
    type: "call",
    rid: "b",
    session: "c2",
    action: same,
    confirmed: true,
  });
  assert.equal(h.calls.length, 1, "the second waits for the first");
  assert.equal(h.calls[0].notes, 1);
  release();
  await settle();
  assert.equal(h.calls.length, 2);
  assert.equal(h.calls[1].notes, 1, "the first call's note went first");
  assert.equal(h.notes(), 0);
});

test("a note that could not be removed stops every later call", async () => {
  let removable = false;
  const h = harness({
    box: (box) => ({ ...box, called: (id) => removable && box.called(id) }),
  });
  await h.emit(open());
  const action = send("codex:1");
  await h.emit({
    type: "call",
    rid: "a",
    session: "c1",
    action,
    confirmed: true,
  });
  await h.emit({
    type: "call",
    rid: "b",
    session: "c1",
    action,
    confirmed: true,
  });
  assert.equal(h.calls.length, 1);
  assert.match(h.sent.at(-1).error, /could not be removed/);
  removable = true;
  await h.emit({
    type: "call",
    rid: "c",
    session: "c1",
    action,
    confirmed: true,
  });
  assert.equal(h.calls.length, 2, "once it goes, calls go again");
});

test("a turn another tab begins never takes the answer of a turn a message began", async () => {
  const h = harness();
  h.leave("c1", "m-1", "[Agent HUD · from Codex · 审 · m-1]\n结论？");
  await h.emit(open());
  h.running.look();
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "x",
    delivered: "m-1",
  });
  await h.emit({ type: "turn", session: "c1", phase: "started", turn: "y" });
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "completed",
    turn: "x",
    reply: "可以合并",
  });
  const answered = h.records().find((r) => r.turnID === "x");
  assert.deepEqual(
    [answered.turnID, answered.state, answered.delivered, answered.message],
    ["x", "completed", "m-1", "可以合并"],
  );
  h.leave("c1", "m-2", "next");
  h.running.look();
  assert.equal(of(h, "deliver").length, 1, "y still runs: nothing more goes");
  await h.emit({ type: "turn", session: "c1", phase: "completed", turn: "y" });
  // Agent HUD keeps one record a conversation: the one with the answer stands alone before y's replaces it.
  assert.deepEqual(
    h.records().map((r) => r.turnID),
    ["x"],
  );
  h.running.look();
  assert.equal(of(h, "deliver").length, 1, "nor does a message go meanwhile");
  h.clock.now += 10_001;
  h.running.look();
  assert.deepEqual(
    h.records().map((r) => [r.turnID, r.state]),
    [["y", "completed"]],
  );
  assert.equal(of(h, "deliver").length, 2);
});

test("a bridge standing by for another profile holds nothing, takes nothing and calls nothing", async () => {
  const h = harness({
    owner: { holds: () => false, has: () => false, release() {} },
  });
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  assert.equal(h.sent.length, 0);
  const [name] = readdirSync(join(h.channel, "observers"));
  const note = JSON.parse(
    readFileSync(join(h.channel, "observers", name), "utf8"),
  );
  assert.deepEqual(note.sessions, []);
  const action = { agent_hud: "list_sessions" };
  await h.emit({ type: "call", rid: "r", session: "c1", action });
  assert.match(h.sent.at(-1).error, /another Chrome profile/);
  assert.equal(h.calls.length, 0);
});

test("a handed message carries the time it must go in by, and is cancelled once the bridge gives up", async () => {
  const h = harness();
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  const [handed] = of(h, "deliver");
  assert.equal(handed.deadline, h.clock.now + 5 * 60_000);
  h.clock.now += 10 * 60_000 + 1;
  h.running.look();
  assert.deepEqual(h.sent.at(-1), {
    type: "cancel",
    session: "c1",
    message: "m-1",
  });
  const [ended] = h.records();
  assert.deepEqual([ended.state, ended.stopReason], ["ended", "error"]);
});

test("a held message the person lets go waits until its conversation can take it", async () => {
  const h = harness();
  h.leave("c1", "m-1", "see .private/keys.txt");
  await h.emit(open());
  h.running.look();
  await h.emit(open(false));
  await h.emit({ type: "release", rid: "r1", session: "c1", message: "m-1" });
  assert.deepEqual(h.sent.at(-1), {
    type: "result",
    rid: "r1",
    ok: true,
    queued: true,
  });
  assert.deepEqual(of(h, "unheld").at(-1), {
    type: "unheld",
    session: "c1",
    message: "m-1",
  });
  h.running.look();
  assert.equal(of(h, "deliver").length, 0, "not while it is busy");
  await h.emit(open(true));
  h.running.look();
  const [handed] = of(h, "deliver");
  assert.deepEqual(handed.message, {
    id: "m-1",
    text: "see .private/keys.txt",
  });
  await h.emit({ type: "discard", rid: "r2", session: "c1", message: "m-1" });
  assert.equal(
    h.sent.at(-1).ok,
    false,
    "a decided message takes no second decision",
  );
});

test("a held message is shown again on a tab that begins holding its conversation, and unheld when dropped", async () => {
  const h = harness();
  h.leave("c1", "m-1", "see .private/keys.txt");
  await h.emit(open());
  h.running.look();
  assert.equal(of(h, "held").length, 1);
  await h.emit({ type: "replay", sessions: ["c1"] });
  assert.equal(of(h, "held").length, 2);
  await h.emit({ type: "discard", rid: "r", session: "c1", message: "m-1" });
  assert.deepEqual(of(h, "unheld").at(-1), {
    type: "unheld",
    session: "c1",
    message: "m-1",
  });
  await h.emit({ type: "replay", sessions: ["c1"] });
  assert.equal(
    of(h, "held").length,
    2,
    "a dropped message is never shown again",
  );
});

test("what is owed is written before the mailbox marks the message taken, and settled once its turn begins", async () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-pending-"));
  const file = join(dir, "pending.json");
  let seen;
  const h = harness({
    dir,
    taken: pending(file),
    box: (box) => ({
      ...box,
      take: (session, owe) =>
        box.take(session, (id) => {
          owe(id);
          const path = join(
            dir,
            "channel",
            "prompts",
            "gemini-web--" + session,
            id + ".json",
          );
          seen = {
            owed: readFileSync(file, "utf8"),
            message: JSON.parse(readFileSync(path, "utf8")),
          };
        }),
    }),
  });
  h.leave("c1", "m-1", "secret words");
  await h.emit(open());
  h.running.look();
  assert.ok(seen.owed.includes('"m-1"'), "owed first");
  assert.equal(seen.message.takenAt, undefined, "then marked taken");
  const disk = readFileSync(file, "utf8");
  assert.deepEqual(JSON.parse(disk), [
    ["m-1", { session: "c1", kind: "handed", since: h.clock.now }],
  ]);
  assert.ok(!disk.includes("secret words"));
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.deepEqual(JSON.parse(readFileSync(file, "utf8")), []);
});

test("what an ended bridge owed is settled one by one once another becomes active", async () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-leftover-"));
  const file = join(dir, "pending.json");
  const message = (session, id, fields) => {
    const box = join(dir, "channel", "prompts", "gemini-web--" + session);
    mkdirSync(box, { recursive: true });
    writeFileSync(
      join(box, id + ".json"),
      JSON.stringify({ text: "x", at: 1, ...fields }),
    );
    return join(box, id + ".json");
  };
  message("c1", "m-1", { takenAt: 1, startedAt: 1 });
  message("c2", "m-2", { takenAt: 1, startedAt: 1 });
  const unmarked = message("c3", "m-3", {});
  const left = pending(file);
  left.add("m-1", "c1", "handed", Date.now() - 11 * 60_000); // past any page's deadline
  left.add("m-2", "c2", "held");
  left.add("m-3", "c3", "taken");
  const h = harness({ dir, taken: pending(file) });
  h.running.look();
  const ends = Object.fromEntries(
    h.records().map((r) => [r.delivered, [r.state, r.stopReason]]),
  );
  assert.deepEqual(ends, {
    "m-1": ["ended", "error"],
    "m-2": ["ended", "aborted"],
  });
  assert.match(
    JSON.parse(readFileSync(unmarked, "utf8")).refused,
    /bridge ended/,
  );
  assert.deepEqual(pending(file).load(), []);
});
