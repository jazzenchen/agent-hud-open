import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pending } from "../bridge/pending.mjs";

const file = () =>
  join(mkdtempSync(join(tmpdir(), "gemini-web-taken-")), "pending.json");

test("what is owed is kept by id alone, and stays until each entry is removed", () => {
  const path = file();
  const kept = pending(path);
  kept.add("m-1", "c1", "taken");
  kept.add("__proto__", "c2", "held");
  kept.remove("m-1");
  const next = pending(path);
  assert.deepEqual(next.load(), [
    { id: "__proto__", session: "c2", kind: "held" },
  ]);
  assert.equal(next.load().length, 1, "reading is not settling");
  next.remove("__proto__");
  assert.deepEqual(pending(path).load(), []);
  assert.equal(
    Object.prototype.session,
    undefined,
    "no id reaches a prototype",
  );
});

test("an entry that cannot be written throws, so its message is never marked taken", () => {
  const dir = mkdtempSync(join(tmpdir(), "gemini-web-taken-"));
  const blocked = join(dir, "not-a-folder");
  writeFileSync(blocked, "");
  assert.throws(() =>
    pending(join(blocked, "pending.json")).add("m-1", "c1", "taken"),
  );
});

test("a handed entry keeps when it was handed", () => {
  const path = file();
  pending(path).add("m-1", "c1", "handed", 1234);
  assert.deepEqual(pending(path).load(), [
    { id: "m-1", session: "c1", kind: "handed", since: 1234 },
  ]);
});

test("an entry is owed until it is removed", () => {
  const kept = pending(file());
  kept.add("m-1", "c1", "taken");
  assert.equal(kept.has("m-1"), true);
  kept.remove("m-1");
  assert.equal(kept.has("m-1"), false);
});
