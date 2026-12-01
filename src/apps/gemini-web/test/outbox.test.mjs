// The way turn records go out to Agent HUD.
import { test } from "node:test";
import assert from "node:assert/strict";
import { outbox } from "../bridge/outbox.mjs";

function setup() {
  const clock = { now: 0 };
  const written = [];
  const done = [];
  let failing = false;
  const records = {
    put(value) {
      if (failing) throw new Error("The disk is full");
      written.push(value.turnID + ":" + value.state);
    },
  };
  const out = outbox({ records, now: () => clock.now, linger: 100 });
  return { clock, written, done, out, fail: (on) => (failing = on) };
}

test("a record settling a delivered message stands alone; later ones wait in order, and of a row that settles nothing only the newest goes", () => {
  const { clock, written, done, out } = setup();
  const answer = { turnID: "x", delivered: "m-1", state: "completed" };
  out.put("c1", answer, () => done.push("m-1"));
  out.put("c1", { turnID: "y", state: "running" });
  out.put("c1", { turnID: "y", state: "completed" });
  const failed = { turnID: "message-m-2", delivered: "m-2", state: "ended" };
  out.put("c1", failed, () => done.push("m-2"));
  out.put("c1", { turnID: "z", state: "running" });
  out.put("c2", { turnID: "w", state: "running" });
  assert.deepEqual(
    written,
    ["x:completed", "w:running"],
    "another conversation's goes at once",
  );
  assert.deepEqual(done, ["m-1"]);
  assert.equal(out.busy("c1"), true);
  assert.equal(out.busy("c2"), false);
  clock.now = 101;
  out.flush();
  assert.deepEqual(written.slice(2), ["y:completed", "message-m-2:ended"]);
  assert.deepEqual(done, ["m-1", "m-2"]);
  clock.now = 202;
  out.flush();
  assert.equal(written.at(-1), "z:running");
  assert.equal(out.busy("c1"), false);
});

test("a record that could not be written goes on a later flush, and only then is what it settles settled", () => {
  const { written, done, out, fail } = setup();
  fail(true);
  const began = { turnID: "t", delivered: "m-1", state: "running" };
  out.put("c1", began, () => done.push("m-1"));
  assert.deepEqual(done, []);
  assert.equal(out.busy("c1"), true, "no message goes to it meanwhile");
  out.flush();
  assert.deepEqual(done, [], "still not on disk");
  fail(false);
  out.flush();
  assert.deepEqual(written, ["t:running"]);
  assert.deepEqual(done, ["m-1"]);
  assert.equal(out.busy("c1"), false, "a turn's start settles no answer");
});

test("a settling record a bridge before this one wrote moments ago stands its time still", () => {
  const written = [];
  const records = { put: (value) => written.push(value.turnID) };
  const clock = { now: 1_000 };
  const answer = { delivered: "m-1", state: "completed" };
  const out = outbox({
    records,
    now: () => clock.now,
    linger: 100,
    earlier: [
      { session: "c1", value: answer, written: 950 },
      { session: "c2", value: answer, written: 800 },
      { session: "c3", value: { state: "completed" }, written: 990 },
    ],
  });
  assert.equal(out.busy("c1"), true);
  assert.equal(out.busy("c2"), false, "its time passed");
  assert.equal(out.busy("c3"), false, "it settled nothing");
  out.put("c1", { turnID: "y", state: "running" });
  assert.deepEqual(written, []);
  clock.now = 1_051;
  out.flush();
  assert.deepEqual(written, ["y"]);
});
