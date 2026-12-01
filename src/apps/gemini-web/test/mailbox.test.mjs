import { test } from "node:test";
import assert from "node:assert/strict";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mailbox } from "../bridge/mailbox.mjs";

const channel = () => mkdtempSync(join(tmpdir(), "gemini-web-mailbox-"));
const read = (path) => JSON.parse(readFileSync(path, "utf8"));

test("it says which conversations it holds as Agent HUD reads an observer's word", () => {
  const dir = channel();
  const box = mailbox(dir, "gemini-web");
  box.present(["3f2a1b0c9d8e7f6a", "not an id!", ""]);
  const [name] = readdirSync(join(dir, "observers"));
  assert.match(
    name,
    new RegExp(`^gemini-web@${process.pid}-[0-9a-f]{12}\\.json$`),
  );
  const note = read(join(dir, "observers", name));
  assert.equal(note.client, "gemini-web");
  assert.equal(note.pid, process.pid);
  assert.deepEqual(note.sessions, ["3f2a1b0c9d8e7f6a"]);
  box.absent();
  assert.deepEqual(readdirSync(join(dir, "observers")), []);
});

test("it claims the oldest waiting message once, past cancelled and expired ones", () => {
  const dir = channel();
  const box = join(dir, "prompts", "gemini-web--c1");
  mkdirSync(box, { recursive: true });
  writeFileSync(
    join(box, "m-b.json"),
    JSON.stringify({ text: "second", at: 2 }),
  );
  writeFileSync(
    join(box, "m-a.json"),
    JSON.stringify({ text: "first", at: 1 }),
  );
  writeFileSync(
    join(box, "m-c.json"),
    JSON.stringify({ text: "withdrawn", at: 0 }),
  );
  writeFileSync(join(box, "m-c.cancel"), "");
  writeFileSync(
    join(box, "m-d.json"),
    JSON.stringify({ text: "too late", at: 0, expiresAt: 1 }),
  );
  const mail = mailbox(dir, "gemini-web");
  assert.deepEqual(mail.boxes(), ["c1"]);
  assert.deepEqual(mail.take("c1"), { id: "m-a", text: "first" });
  const taken = read(join(box, "m-a.json"));
  assert.ok(taken.takenAt && taken.startedAt);
  assert.ok(existsSync(join(box, "m-a.claim")));
  assert.ok(read(join(box, "m-c.json")).cancelledAt);
  assert.ok(read(join(box, "m-d.json")).expiredAt);
  assert.deepEqual(mail.take("c1"), { id: "m-b", text: "second" });
  assert.equal(mail.take("c1"), undefined);
  // Another client's box and a bad id are never this client's.
  assert.equal(mail.take("../c1"), undefined);
});

test("a call is noted under this process, so Agent HUD names its sender", () => {
  const dir = channel();
  const mail = mailbox(dir, "gemini-web", 5151);
  mail.calling("c1", "send_message", { reply_to: "m-1", text: "ok" }, "call-1");
  const folder = join(dir, "calls", "5151");
  const [name] = readdirSync(folder);
  const note = read(join(folder, name));
  assert.equal(note.sessionId, "gemini-web:c1");
  assert.equal(note.tool, "send_message");
  assert.deepEqual(note.arguments, { reply_to: "m-1", text: "ok" });
  mail.called("call-1");
  assert.deepEqual(readdirSync(folder), []);
});
