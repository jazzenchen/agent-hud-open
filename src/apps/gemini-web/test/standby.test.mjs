// Standing by because the turn records cannot be read as the bridge takes over.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pending } from "../bridge/pending.mjs";
import { harness, open, unreadable } from "./bridge-harness.mjs";

const of = (h, type) => h.sent.filter((message) => message.type === type);
const folder = () => mkdtempSync(join(tmpdir(), "gemini-web-standby-"));
const said = (phase, turn, delivered, reply) => ({
  type: "turn",
  session: "c1",
  phase,
  turn,
  delivered,
  reply,
});

/** A bridge that ended left message m-1 handed to a page; the next one cannot read the records until `read()`. */
function behind(put = (records, value) => records.put(value)) {
  const dir = folder();
  const box = join(dir, "channel", "prompts", "gemini-web--c1");
  mkdirSync(box, { recursive: true });
  const message = { text: "x", at: 1, takenAt: 1, startedAt: 1 };
  writeFileSync(join(box, "m-1.json"), JSON.stringify(message));
  const file = join(dir, "pending.json");
  pending(file).add("m-1", "c1", "handed", Date.now());
  let readable = false;
  const h = harness({
    dir,
    taken: pending(file),
    records: (records) => ({
      ...records,
      put: (value) => put(records, value),
      rescan() {
        if (!readable) throw new Error("EIO: i/o error, scandir");
        return records.rescan();
      },
    }),
  });
  return {
    h,
    mailbox: join(box, "m-1.json"),
    owed: () => pending(file).load(),
    read: () => (readable = true),
  };
}

test("what the pages say while the records cannot be read waits, and is taken up in order once they can", async () => {
  const { h, owed, read } = behind();
  await h.emit(open());
  await h.emit(said("started", "x", "m-1"));
  await h.emit(said("completed", "x", "m-1", "可以合并"));
  await h.emit(said("started", "y"));
  assert.deepEqual(h.records(), [], "nothing recorded while it stands by");
  read();
  // The word that finds them readable goes after those that waited.
  await h.emit(said("completed", "y"));
  const [first] = h.records();
  assert.deepEqual(
    [first.turnID, first.state, first.delivered, first.message],
    ["x", "completed", "m-1", "可以合并"],
  );
  assert.deepEqual(owed(), []);
  h.clock.now += 10_001;
  h.running.look();
  assert.deepEqual(
    h.records().map((r) => [r.turnID, r.state]),
    [["y", "completed"]],
  );
});

test("a message the pages spoke of while the bridge stood by is not ended as unanswered, however long it stood by", async () => {
  const { h, owed, read } = behind();
  await h.emit(open());
  await h.emit(said("started", "x", "m-1"));
  await h.emit(said("completed", "x", "m-1", "可以合并"));
  h.clock.now += 10 * 60_000 + 1;
  read();
  h.running.look();
  const [record] = h.records();
  assert.deepEqual([record.state, record.message], ["completed", "可以合并"]);
  assert.deepEqual(of(h, "cancel"), []);
  assert.deepEqual(owed(), []);
});

test("nor is one whose first word comes as the records read again, after as long", async () => {
  const { h, owed, read } = behind();
  await h.emit(open());
  h.clock.now += 10 * 60_000 + 1;
  read();
  await h.emit(said("completed", "x", "m-1", "可以合并"));
  const [record] = h.records();
  assert.deepEqual([record.state, record.message], ["completed", "可以合并"]);
  assert.deepEqual(owed(), []);
});

test("a page's word that a message failed, said while the records cannot be read, ends it as the bridge takes over", async () => {
  const { h, owed, read } = behind();
  await h.emit({ type: "failed", session: "c1", message: "m-1" });
  assert.deepEqual(h.records(), []);
  read();
  h.running.look();
  const [ended] = h.records();
  assert.deepEqual([ended?.stopReason, ended?.delivered], ["error", "m-1"]);
  assert.deepEqual(owed(), []);
});

test("a queued failure settles an owed handoff even while its mailbox file cannot be read", async (t) => {
  const { h, mailbox, owed, read } = behind();
  const heal = unreadable(t, "readFileSync", mailbox);
  await h.emit({ type: "failed", session: "c1", message: "m-1" });
  assert.deepEqual(h.records(), []);

  read();
  h.running.look();
  const [ended] = h.records();
  assert.deepEqual(
    [ended?.delivered, ended?.state, ended?.stopReason],
    ["m-1", "ended", "error"],
  );
  assert.deepEqual(owed(), []);
  heal();
  h.clock.now += 10 * 60_000 + 1;
  h.running.look();
  assert.deepEqual(of(h, "cancel"), []);
});

test("a queued completion prevents a later timeout even if seal and the first writes fail", async (t) => {
  const written = [];
  let writes = 0;
  let heal;
  const { h, mailbox, owed, read } = behind((records, value) => {
    writes += 1;
    if (writes === 1) heal();
    if (writes <= 2) throw Object.assign(new Error("write"), { code: "EIO" });
    const file = records.put(value);
    written.push([value.delivered, value.state]);
    return file;
  });
  heal = unreadable(t, "readFileSync", mailbox);
  await h.emit(said("completed", "x", "m-1", "done"));
  h.clock.now += 10 * 60_000 + 1;

  read();
  h.running.look();
  assert.equal(writes, 2);
  assert.deepEqual(h.records(), []);
  assert.equal(owed().length, 1);
  h.running.look();
  assert.deepEqual(owed(), []);
  h.clock.now += 10_001;
  h.running.look();
  assert.deepEqual(written, [["m-1", "completed"]]);
  const [record] = h.records();
  assert.deepEqual([record.state, record.message], ["completed", "done"]);
});

test("an answer that cannot be read as a bridge takes over stays: it stands by until it can read it", async (t) => {
  const dir = folder();
  const first = harness({ dir });
  first.leave("c1", "m-1", "review this");
  await first.emit(open());
  first.running.look();
  await first.emit(said("started", "x", "m-1"));
  await first.emit(said("completed", "x", "m-1", "可以合并"));
  const turns = join(dir, "turns");
  const [name] = readdirSync(turns);
  // That bridge ends at once; the disk fails the next one at the answer it wrote.
  const heal = unreadable(t, "readFileSync", join(turns, name));
  const next = harness({ dir });
  await next.emit(open());
  await next.emit(said("started", "y"));
  assert.deepEqual(readdirSync(turns), [name], "the answer stays");
  assert.deepEqual(of(next, "standby"), [], "and the bridge stands by");
  heal();
  next.running.look();
  assert.deepEqual(
    next.records().map((r) => [r.turnID, r.message]),
    [["x", "可以合并"]],
    "standing its time still",
  );
  next.clock.now += 11_000;
  next.running.look();
  assert.deepEqual(
    next.records().map((r) => r.turnID),
    ["y"],
  );
});

test("why the records cannot be read is logged again once its code or words change, not while they stay", () => {
  let failure = ["EIO", "cannot read"];
  let writable = false;
  const logged = [];
  const h = harness({
    log(event, { code, error }) {
      if (!writable || event !== "rescan-failed") return false;
      logged.push([code, error]);
      return true;
    },
    records: (records) => ({
      ...records,
      rescan() {
        throw Object.assign(new Error(failure[1]), { code: failure[0] });
      },
    }),
  });
  h.running.look();
  assert.deepEqual(logged, []);
  writable = true;
  h.running.look();
  h.running.look();
  failure = ["EACCES", "cannot read"];
  h.running.look();
  h.running.look();
  failure = ["EACCES", "still cannot read"];
  h.running.look();
  assert.deepEqual(logged, [
    ["EIO", "cannot read"],
    ["EACCES", "cannot read"],
    ["EACCES", "still cannot read"],
  ]);
});
