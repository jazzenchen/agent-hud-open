// One Chrome profile served at a time.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { profiles } from "../bridge/profile.mjs";
import { harness, open } from "./bridge-harness.mjs";

const of = (h, type) => h.sent.filter((message) => message.type === type);
const note = () =>
  join(mkdtempSync(join(tmpdir(), "gemini-web-profile-")), "profile.json");

test("the first profile to ask is served, by a note that appears whole", () => {
  const file = note();
  assert.equal(profiles(file).served("p1"), "p1");
  assert.equal(profiles(file).served("p2"), "p1", "a second one stands by");
  assert.deepEqual(
    readdirSync(dirname(file)),
    ["profile.json"],
    "nothing aside",
  );
});

test("a note that says nothing whole, or that cannot be read, stands until a reset: no bridge repairs it", async () => {
  const file = note();
  writeFileSync(file, ""); // what a bridge ending halfway through writing it once left
  assert.equal(profiles(file).served("p2"), undefined);
  assert.equal(readFileSync(file, "utf8"), "", "left as it was");
  assert.equal(profiles(file).broken(), true);
  const unreadable = note();
  mkdirSync(unreadable);
  assert.equal(profiles(unreadable).served("p1"), undefined);
  assert.equal(profiles(unreadable).broken(), false);
  const h = harness({ served: profiles(file) });
  await h.emit({ type: "hello", rid: "h", profile: "p1" });
  const said = h.sent.find((message) => message.rid === "h");
  assert.equal(said.standby, true);
  assert.match(said.error, /--reset-profile/);
});

test("a bridge reads the note only while it holds the lock, and lets the lock go when the note names another", async () => {
  const steps = [];
  const owner = {
    holds() {
      steps.push("lock");
      return true;
    },
    release() {
      steps.push("release");
    },
  };
  const served = {
    served() {
      steps.push("read");
      return "p0";
    },
  };
  const h = harness({ owner, served });
  h.running.look();
  assert.deepEqual(steps.slice(0, 3), ["lock", "read", "release"]);
});

test("a bridge of a profile not served takes nothing, records no turn and calls nothing", async () => {
  const file = note();
  writeFileSync(file, JSON.stringify({ profile: "p0" }));
  const h = harness({ served: profiles(file) });
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  assert.equal(of(h, "deliver").length, 0);
  await h.emit({ type: "turn", session: "c1", phase: "started", turn: "t" });
  assert.equal(h.records().length, 0, "the active one's records stand");
  const action = { agent_hud: "list_sessions" };
  await h.emit({ type: "call", rid: "r", session: "c1", action });
  assert.match(h.sent.at(-1).error, /another Chrome profile/);
  await h.emit({ type: "hello", rid: "h", profile: "p1" });
  assert.equal(h.sent.at(-1).standby, true);
});

test("a bridge once active serves its profile until it ends, whatever the note says after", async () => {
  let current = "p1";
  const h = harness({ served: { served: () => current } });
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  assert.equal(of(h, "deliver").length, 1);
  current = "p2";
  await h.emit({
    type: "turn",
    session: "c1",
    phase: "started",
    turn: "t",
    delivered: "m-1",
  });
  assert.equal(h.records()[0].delivered, "m-1", "its turns are still its own");
  assert.deepEqual(of(h, "standby"), [{ type: "standby", standby: false }]);
});

test("a bridge learns its profile from the worker's hello, and takes nothing before", async () => {
  const h = harness({ profile: null });
  h.leave("c1", "m-1", "x");
  await h.emit(open());
  h.running.look();
  assert.equal(of(h, "deliver").length, 0);
  await h.emit({ type: "hello", rid: "h", profile: "p9" });
  const said = h.sent.find((message) => message.rid === "h");
  assert.equal(said.standby, false);
  assert.deepEqual(of(h, "standby"), [{ type: "standby", standby: false }]);
  h.running.look();
  assert.equal(of(h, "deliver").length, 1);
});
