import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { bounded, fitted, record, turnRecords } from "../bridge/records.mjs";
import { unreadable } from "./bridge-harness.mjs";

test("a prompt is kept to 8 KiB of UTF-8, never splitting a character", () => {
  assert.equal(bounded("字字字", 7), "字字");
  assert.equal(bounded("ab😀", 5), "ab");
  const value = record({
    session: "c1",
    turn: "t1",
    state: "running",
    startedAtMs: 1,
    prompt: "字".repeat(5_000),
  });
  assert.ok(Buffer.byteLength(value.prompt) <= 8 * 1024);
  assert.equal(
    record({ session: "c1", turn: "t1", state: "running", startedAtMs: 1 })
      .prompt,
    undefined,
  );
});

const done = (session, turn, at) =>
  record({
    session,
    turn,
    state: "completed",
    startedAtMs: at,
    observedAtMs: at + 1,
  });

test("a record reads as one of Agent HUD's observer records", () => {
  const value = record({
    session: "c1",
    turn: "t1",
    state: "running",
    startedAtMs: 10,
    observedAtMs: 5,
    delivered: "m-1",
  });
  assert.equal(value.version, 1);
  assert.equal(value.sessionID, "gemini-web:c1");
  assert.equal(value.turnID, "t1");
  assert.equal(value.observedAtMs, 10, "never before its turn began");
  assert.equal(value.title, "Gemini");
  assert.equal(value.delivered, "m-1");
});

test("the reply is cut to 40,000 characters, and the record to what Agent HUD reads", () => {
  const base = done("c1", "t1", 1);
  const ascii = fitted({ ...base, message: "a".repeat(50_000) });
  assert.equal(ascii.message.length, 40_000);
  const wide = fitted({ ...base, message: "字".repeat(50_000) });
  assert.ok(Buffer.byteLength(JSON.stringify(wide)) <= 60 * 1024);
  assert.ok(Array.from(wide.message).length > 10_000);
  const emoji = fitted({ ...base, message: "😀".repeat(30_000) });
  assert.ok(
    !/[\uD800-\uDBFF]$/.test(emoji.message),
    "no half of a character is left at the cut",
  );
});

test("only each conversation's latest turn stays, named by its session and turn", () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-turns-"));
  const records = turnRecords(dir);
  const first = records.put(done("c1", "t1", 1));
  const hash = createHash("sha256").update("gemini-web:c1\0t1").digest("hex");
  assert.equal(basename(first), hash + ".json");
  records.put(done("c1", "t2", 2));
  records.put(done("c2", "t1", 3));
  const names = readdirSync(dir);
  assert.equal(names.length, 2);
  const turns = names
    .map((name) => JSON.parse(readFileSync(join(dir, name), "utf8")).turnID)
    .sort();
  assert.deepEqual(turns, ["t1", "t2"]);
  // A later run keeps what is there.
  turnRecords(dir);
  assert.equal(readdirSync(dir).length, 2);
});

test("the newest record each conversation left is told, with when it was written", () => {
  const folder = mkdtempSync(join(tmpdir(), "gemini-web-recent-"));
  const at = Date.now();
  const value = record({
    session: "c1",
    turn: "t1",
    state: "completed",
    startedAtMs: at,
    observedAtMs: at,
    delivered: "m-1",
    message: "可以合并",
  });
  const file = turnRecords(folder).put(value);
  const [told] = turnRecords(folder).recent();
  assert.equal(told.session, "c1");
  assert.equal(told.value.delivered, "m-1");
  assert.equal(told.written, statSync(file).mtimeMs);
});

for (const call of ["statSync", "readFileSync"])
  test(`a record ${call} cannot read as the folder is read again stays, and its error is thrown`, (t) => {
    const folder = mkdtempSync(join(tmpdir(), "gemini-web-unreadable-"));
    const file = turnRecords(folder).put(done("c1", "t1", Date.now()));
    const records = turnRecords(folder);
    writeFileSync(join(folder, "junk.json"), "{");
    const heal = unreadable(t, call, file);
    assert.throws(() => records.rescan(), { code: "EIO" });
    turnRecords(folder); // A bridge starting meanwhile starts, and leaves it too.
    heal();
    assert.deepEqual(
      readdirSync(folder),
      [basename(file)],
      "it stays; only what is no record went",
    );
    // Neither a folder nor a file gone by the time it is read stops a rescan.
    mkdirSync(join(folder, "folder.json"));
    symlinkSync("nowhere", join(folder, "gone.json"));
    assert.equal(records.rescan()[0].value.turnID, "t1");
  });
