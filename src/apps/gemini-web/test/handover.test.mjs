// Taking over from a bridge that ended, and what goes wrong on the way.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pending } from "../bridge/pending.mjs";
import { harness, open } from "./bridge-harness.mjs";

const of = (h, type) => h.sent.filter((message) => message.type === type);
const folder = () => mkdtempSync(join(tmpdir(), "gemini-web-handover-"));

/** A folder whose mailbox holds message `id` for `session`, marked taken by a bridge that ended owing it as `kind`. */
function left(session, id, kind, since) {
  const dir = folder();
  const box = join(dir, "channel", "prompts", "gemini-web--" + session);
  mkdirSync(box, { recursive: true });
  const taken = { text: "x", at: 1, takenAt: 1, startedAt: 1 };
  writeFileSync(join(box, id + ".json"), JSON.stringify(taken));
  const file = join(dir, "pending.json");
  pending(file).add(id, session, kind, since);
  return { dir, file };
}

test("a message an ended bridge handed waits as handed while a page may still put it in, and its turn settles it", async () => {
  const { dir, file } = left("c1", "m-1", "handed", Date.now());
  const h = harness({ dir, taken: pending(file) });
  await h.emit(open());
  h.running.look();
  assert.equal(h.records().length, 0, "not ended while a page may have it");
  h.leave("c1", "m-2", "next");
  h.running.look();
  assert.equal(of(h, "deliver").length, 0, "nor does another go meanwhile");
  // The page that had it says its turn began: through the worker, which kept the word for the next bridge.
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  const [began] = h.records();
  assert.deepEqual([began.state, began.delivered], ["running", "m-1"]);
  assert.deepEqual(pending(file).load(), []);
});

test("a message an ended bridge handed ends as failed only once no page can put it in", async () => {
  const { dir, file } = left("c1", "m-1", "handed", Date.now());
  const h = harness({ dir, taken: pending(file) });
  await h.emit(open());
  h.running.look();
  h.clock.now += 10 * 60_000 + 1;
  h.running.look();
  const cancel = { type: "cancel", session: "c1", message: "m-1" };
  assert.deepEqual(h.sent.at(-1), cancel);
  const [ended] = h.records();
  assert.deepEqual(
    [ended.state, ended.stopReason, ended.delivered],
    ["ended", "error", "m-1"],
  );
  assert.deepEqual(pending(file).load(), []);
});

test("what is owed stays while the disk cannot say what became of it, and is settled once it can", () => {
  const { dir, file } = left("c1", "m-1", "taken");
  let readable = false;
  const h = harness({
    dir,
    taken: pending(file),
    box: (box) => ({
      ...box,
      seal: (...args) => (readable ? box.seal(...args) : "retry"),
    }),
  });
  h.running.look();
  h.running.look();
  assert.equal(pending(file).load().length, 1, "kept while it could not tell");
  assert.equal(h.records().length, 0);
  readable = true;
  h.running.look();
  const [ended] = h.records();
  assert.deepEqual([ended.delivered, ended.stopReason], ["m-1", "error"]);
  assert.deepEqual(pending(file).load(), []);
});

test("a message is owed until the record saying its turn began is on disk", async () => {
  const dir = folder();
  const file = join(dir, "pending.json");
  let failing = true;
  const h = harness({
    dir,
    taken: pending(file),
    records: (records) => ({
      put(value) {
        if (failing) throw new Error("The disk is full");
        return records.put(value);
      },
    }),
  });
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.equal(pending(file).load().length, 1, "nothing says its turn began");
  failing = false;
  h.running.look();
  assert.equal(h.records()[0].delivered, "m-1");
  assert.deepEqual(pending(file).load(), []);
});

test("a turn no page watches any more ends, and its conversation takes messages again", async () => {
  const h = harness();
  await h.emit(open());
  await h.emit({ type: "turn", session: "c1", phase: "started", turn: "t" });
  h.leave("c1", "m-1", "x");
  h.running.look();
  assert.equal(of(h, "deliver").length, 0);
  h.clock.now += 35 * 60_000 + 1;
  h.running.look();
  const [ended] = h.records();
  assert.deepEqual(
    [ended.turnID, ended.state, ended.stopReason],
    ["t", "ended", "error"],
  );
  assert.equal(of(h, "deliver").length, 1);
});

test("a message no tab could take as it came waits for the next moment its conversation can take one", async () => {
  const dir = folder();
  const file = join(dir, "pending.json");
  const h = harness({ dir, taken: pending(file) });
  h.leave("c1", "m-1", "review this");
  await h.emit(open());
  h.running.look();
  assert.equal(of(h, "deliver").length, 1);
  await h.emit(open(false));
  await h.emit({ type: "unrouted", session: "c1", message: "m-1" });
  assert.equal(h.records().length, 0, "not ended: no page has it");
  assert.equal(pending(file).load()[0].kind, "held", "and no page can");
  h.running.look();
  assert.equal(of(h, "deliver").length, 1, "not while it cannot take one");
  await h.emit(open(true));
  h.running.look();
  const delivered = of(h, "deliver");
  assert.equal(delivered.length, 2);
  assert.deepEqual(delivered[1].message, { id: "m-1", text: "review this" });
});

test("a call left unanswered takes the relay with it, and nothing is called until Agent HUD answers again", async () => {
  let answering = false;
  let made = 0;
  const h = harness({
    call: async () => {
      if (++made === 1) {
        const error = new Error("No answer from Agent HUD's relay");
        error.code = "ETIMEDOUT";
        throw error;
      }
      return { error: false, value: { delivered: true }, text: "" };
    },
    tools: async () => {
      if (!answering) throw new Error("No answer from Agent HUD's relay");
      return ["send_message"];
    },
  });
  await h.emit(open());
  const action = { agent_hud: "send_message", to: "codex:1", text: "x" };
  const call = (rid) => ({ type: "call", rid, session: "c1", action });
  await h.emit({ ...call("a"), confirmed: true });
  assert.equal(h.sent.at(-1).uncertain, true);
  assert.equal(h.closed(), 1, "the relay went with it");
  await h.emit({ ...call("b"), confirmed: true });
  assert.match(h.sent.at(-1).error, /has not answered/);
  assert.equal(h.calls.length, 1, "nothing more was called");
  assert.equal(h.notes(), 0, "nor noted");
  answering = true;
  await h.emit({ ...call("c"), confirmed: true });
  assert.equal(h.calls.length, 2);
  assert.equal(h.sent.at(-1).ok, true);
});

test("a turn the worker kept for the next bridge settles the message it took over, even before its first look", async () => {
  const { dir, file } = left("c1", "m-1", "handed", Date.now());
  const h = harness({ dir, taken: pending(file) });
  // The worker hands over what it kept before the tab's state says which conversation it holds.
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.deepEqual(pending(file).load(), [], "settled, not adopted after");
  h.clock.now += 10 * 60_000 + 1;
  h.running.look();
  assert.equal(of(h, "cancel").length, 0, "never ended as failed");
  const [began] = h.records();
  assert.deepEqual([began.state, began.delivered], ["running", "m-1"]);
});

test("a page's word that a message it had failed, kept for the next bridge, ends it at once", async () => {
  const { dir, file } = left("c1", "m-1", "handed", Date.now());
  const h = harness({ dir, taken: pending(file) });
  await h.emit({ type: "failed", session: "c1", message: "m-1" });
  const [ended] = h.records();
  assert.deepEqual([ended.stopReason, ended.delivered], ["error", "m-1"]);
  assert.deepEqual(pending(file).load(), []);
});

test("an entry settled while the disk could not tell about it is not taken over after", async () => {
  const { dir, file } = left("c1", "m-1", "handed", Date.now());
  let readable = false;
  const h = harness({
    dir,
    taken: pending(file),
    box: (box) => ({
      ...box,
      seal: (...args) => (readable ? box.seal(...args) : "retry"),
    }),
  });
  h.running.look();
  // The page's word that its turn began comes before the disk can tell.
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.deepEqual(pending(file).load(), []);
  readable = true;
  h.running.look();
  h.clock.now += 10 * 60_000 + 1;
  h.running.look();
  assert.equal(of(h, "cancel").length, 0, "never ended as failed");
});

test("a message whose file Agent HUD swept is taken over as taken", async () => {
  const dir = folder();
  const file = join(dir, "pending.json");
  pending(file).add("m-1", "c1", "handed", Date.now());
  pending(file).add("m-2", "c2", "taken");
  const h = harness({ dir, taken: pending(file) });
  h.running.look();
  const ended = h.records();
  assert.deepEqual(
    ended.map((r) => [r.delivered, r.stopReason]),
    [["m-2", "error"]],
    "the one no page may have ends; the handed one waits",
  );
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.deepEqual(pending(file).load(), []);
});

test("a message no tab could take keeps the time it was first kept, however often it goes back", async () => {
  const h = harness();
  h.leave("c1", "m-1", "review this");
  await h.emit(open());
  h.running.look();
  await h.emit({ type: "unrouted", session: "c1", message: "m-1" });
  h.clock.now += 40 * 60_000;
  h.running.look();
  assert.equal(of(h, "deliver").length, 2, "handed again");
  await h.emit({ type: "unrouted", session: "c1", message: "m-1" });
  await h.emit(open(false));
  h.clock.now += 21 * 60_000;
  h.running.look();
  const [ended] = h.records();
  assert.deepEqual([ended.delivered, ended.stopReason], ["m-1", "aborted"]);
});

test("the answer a bridge recorded just before it ended stands its time for the bridge after it", async () => {
  const dir = folder();
  const first = harness({ dir });
  first.leave("c1", "m-1", "review this");
  await first.emit(open());
  first.running.look();
  const turn = { type: "turn", session: "c1", turn: "x", delivered: "m-1" };
  await first.emit({ ...turn, phase: "started" });
  await first.emit({ ...turn, phase: "completed", reply: "可以合并" });
  // That bridge ends at once; the next one comes up within the time the answer stands.
  const next = harness({ dir });
  await next.emit(open());
  await next.emit({ type: "turn", session: "c1", phase: "started", turn: "y" });
  assert.deepEqual(
    next.records().map((r) => r.turnID),
    ["x"],
  );
  next.clock.now += 10_001;
  next.running.look();
  assert.deepEqual(
    next.records().map((r) => r.turnID),
    ["y"],
  );
});

test("a bridge that stood by takes over with the answer the one before wrote meanwhile still standing", async () => {
  const dir = folder();
  let free = false;
  // The next bridge of the same profile starts first, and stands by while the other holds the lock.
  const next = harness({ dir, owner: { holds: () => free, release() {} } });
  const first = harness({ dir });
  first.leave("c1", "m-1", "review this");
  await first.emit(open());
  first.running.look();
  const turn = { type: "turn", session: "c1", turn: "x", delivered: "m-1" };
  await first.emit({ ...turn, phase: "started" });
  await first.emit({ ...turn, phase: "completed", reply: "可以合并" });
  free = true; // the first one ended
  await next.emit(open());
  await next.emit({ type: "turn", session: "c1", phase: "started", turn: "y" });
  assert.deepEqual(
    next.records().map((r) => r.turnID),
    ["x"],
  );
  // Its clock began before the answer was written: past the answer's ten seconds by a margin.
  next.clock.now += 11_000;
  next.running.look();
  assert.deepEqual(
    next.records().map((r) => r.turnID),
    ["y"],
  );
});

test("a bridge that cannot read the records again as it takes over stands by, and takes over in full once it can", async () => {
  const { dir, file } = left("c1", "m-1", "taken");
  let readable = false;
  let holding = false;
  const h = harness({
    dir,
    taken: pending(file),
    owner: {
      holds: () => (holding = true),
      release: () => (holding = false),
    },
    records: (records) => ({
      ...records,
      rescan() {
        if (!readable) throw new Error("EIO: i/o error, scandir");
        return records.rescan();
      },
    }),
  });
  await h.emit(open());
  h.leave("c1", "m-2", "next");
  h.running.look();
  h.running.look();
  // It stood by: the lock let go, nothing owed settled, no message taken, and no page told it serves.
  assert.equal(holding, false);
  assert.equal(pending(file).load().length, 1);
  assert.equal(h.records().length, 0);
  assert.deepEqual(of(h, "deliver"), []);
  assert.deepEqual(of(h, "standby"), []);
  readable = true;
  h.running.look();
  // Read at last: it holds the lock, ends what it owed, and says it serves.
  assert.equal(holding, true);
  const [ended] = h.records();
  assert.deepEqual([ended.delivered, ended.stopReason], ["m-1", "error"]);
  assert.deepEqual(pending(file).load(), []);
  assert.deepEqual(of(h, "standby"), [{ type: "standby", standby: false }]);
});
