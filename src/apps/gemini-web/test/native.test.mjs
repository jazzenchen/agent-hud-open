import { test } from "node:test";
import assert from "node:assert/strict";
import { PassThrough } from "node:stream";
import { frame, nativePort } from "../bridge/native.mjs";

test("messages cross in Chrome's framing, however the pipe splits them", async () => {
  const input = new PassThrough();
  const output = new PassThrough();
  const port = nativePort(input, output);
  const got = [];
  port.on("message", (message) => got.push(message));
  const bytes = Buffer.concat([frame({ a: 1 }), frame({ b: "字" })]);
  input.write(bytes.subarray(0, 3));
  input.write(bytes.subarray(3, 9));
  input.write(bytes.subarray(9));
  await new Promise(setImmediate);
  assert.deepEqual(got, [{ a: 1 }, { b: "字" }]);
  port.send({ ok: true });
  const out = output.read();
  assert.equal(out.readUInt32LE(0), out.length - 4);
  assert.deepEqual(JSON.parse(out.subarray(4).toString("utf8")), { ok: true });
});

test("words that are no JSON are skipped, and the next message still reads", async () => {
  const input = new PassThrough();
  const port = nativePort(input, new PassThrough());
  const got = [];
  const unreadable = [];
  port
    .on("message", (message) => got.push(message))
    .on("unreadable", (why) => unreadable.push(why));
  const junk = Buffer.from("not json");
  const head = Buffer.alloc(4);
  head.writeUInt32LE(junk.length, 0);
  input.write(Buffer.concat([head, junk, frame({ next: true })]));
  await new Promise(setImmediate);
  assert.deepEqual(unreadable, ["not JSON"]);
  assert.deepEqual(got, [{ next: true }]);
});

test("a message over Chrome's limit is refused before it is written", () => {
  assert.throws(() => frame({ text: "x".repeat(1024 * 1024) }), /too large/);
});
