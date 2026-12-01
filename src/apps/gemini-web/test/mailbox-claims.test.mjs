// The mailbox's claim under races a review found.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mailbox } from "../bridge/mailbox.mjs";

test("a message another process claimed is never written over from a stale read", () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-claims-"));
  const box = join(dir, "prompts", "gemini-web--c1");
  mkdirSync(box, { recursive: true });
  const waiting = { text: "x", at: 1, expiresAt: 1 };
  writeFileSync(join(box, "m-x.json"), JSON.stringify(waiting));
  writeFileSync(join(box, "m-x.claim"), "");
  writeFileSync(join(box, "m-x.cancel"), "");
  assert.equal(mailbox(dir, "gemini-web").take("c1"), undefined);
  assert.deepEqual(
    JSON.parse(readFileSync(join(box, "m-x.json"), "utf8")),
    waiting,
    "left for the process that claimed it",
  );
});

test("a state another process wrote since the look stands", () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-claims-"));
  const box = join(dir, "prompts", "gemini-web--c1");
  mkdirSync(box, { recursive: true });
  writeFileSync(join(box, "m-y.json"), JSON.stringify({ text: "y", at: 1 }));
  const mail = mailbox(dir, "gemini-web");
  // Another process marks it taken between this look's read and its claim (no claim file of its own).
  const read = readFileSync;
  const taken = { text: "y", at: 1, takenAt: 5, startedAt: 5 };
  let reads = 0;
  const original = JSON.parse;
  JSON.parse = (text, ...rest) => {
    const value = original(text, ...rest);
    if (value?.text === "y" && ++reads === 2) return taken;
    return value;
  };
  try {
    assert.equal(mail.take("c1"), undefined);
  } finally {
    JSON.parse = original;
  }
  assert.equal(read(join(box, "m-y.json"), "utf8").includes("takenAt"), false);
});

test("a note that cannot be written says so, so the call does not go", () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-claims-"));
  const notAFolder = join(dir, "channel");
  writeFileSync(notAFolder, "");
  const mail = mailbox(notAFolder, "gemini-web");
  assert.equal(mail.calling("c1", "send_message", {}, "call-1"), false);
  assert.equal(
    mailbox(dir, "gemini-web").calling("c1", "send_message", {}, "call-2"),
    true,
  );
});

const folder = () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-claims-"));
  const box = join(dir, "prompts", "gemini-web--c1");
  mkdirSync(box, { recursive: true });
  const put = (id, fields = {}) =>
    writeFileSync(
      join(box, id + ".json"),
      JSON.stringify({ text: "x", at: 1, ...fields }),
    );
  const read = (id) =>
    JSON.parse(readFileSync(join(box, id + ".json"), "utf8"));
  return { dir, box, put, read };
};

test("what is owed is heard of before the message is marked taken; an owe that throws leaves it unmarked", () => {
  const { dir, box, put, read } = folder();
  put("m-1");
  const mail = mailbox(dir, "gemini-web");
  let seen;
  const taken = mail.take("c1", (id) => (seen = { id, value: read(id) }));
  assert.deepEqual(taken, { id: "m-1", text: "x" });
  assert.equal(seen.id, "m-1");
  assert.equal(seen.value.takenAt, undefined, "owed first");
  assert.equal(typeof read("m-1").takenAt, "number", "then marked");
  put("m-2", { at: 2 });
  const full = () => {
    throw new Error("The disk is full");
  };
  assert.equal(mail.take("c1", full), undefined);
  assert.equal(read("m-2").takenAt, undefined);
  assert.ok(existsSync(join(box, "m-2.claim")), "left under its claim");
  assert.equal(mail.take("c1"), undefined, "for no process to take again");
});

test("what an ended bridge owed is settled by what the mailbox says of it", () => {
  const { dir, put, read } = folder();
  put("m-taken", { takenAt: 1, startedAt: 1 });
  put("m-open");
  put("m-cancelled", { cancelledAt: 1 });
  put("m-expired", { expiredAt: 1 });
  const mail = mailbox(dir, "gemini-web");
  assert.equal(mail.seal("c1", "m-taken", "ended"), "taken");
  assert.equal(mail.seal("c1", "m-open", "ended"), "refused");
  assert.equal(read("m-open").refused, "ended");
  assert.equal(mail.seal("c1", "m-open", "ended"), "closed", "refused once");
  assert.equal(mail.seal("c1", "m-cancelled", "ended"), "closed");
  assert.equal(mail.seal("c1", "m-expired", "ended"), "closed");
  assert.equal(mail.seal("c1", "m-none", "ended"), "gone");
  assert.equal(mail.seal("c1", "../m-open", "ended"), "gone");
});

test("a call's note says whether it went", () => {
  const { dir } = folder();
  const mail = mailbox(dir, "gemini-web");
  assert.equal(mail.calling("c1", "send_message", {}, "call-1"), true);
  assert.equal(mail.called("call-1"), true);
  assert.equal(mail.called("call-1"), true, "one already gone is gone");
  // A note that cannot be removed: a folder stands where its file would be.
  const name = createHash("sha256").update("call-2").digest("hex") + ".json";
  mkdirSync(join(dir, "calls", String(process.pid), name, "inside"), {
    recursive: true,
  });
  assert.equal(mail.called("call-2"), false);
});

test("a message the disk cannot read now is asked about again, never taken as gone", () => {
  const { dir, box } = folder();
  writeFileSync(join(box, "m-half.json"), "{");
  mkdirSync(join(box, "m-dir.json"));
  const mail = mailbox(dir, "gemini-web");
  assert.equal(mail.seal("c1", "m-half", "ended"), "retry");
  assert.equal(mail.seal("c1", "m-dir", "ended"), "retry");
  assert.equal(mail.seal("c1", "m-none", "ended"), "gone");
});
