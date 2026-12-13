// The order in which an archived row is struck, waits, is wiped and closes, with answers that come at once, late, with a
// reason, or not at all; and what a list shows of it meanwhile.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Leaving, TIMES } from "@agent-hud/ui/lib/leaving";

type Row = { id: string };

/** A clock of its own, run by hand. */
function clock() {
  let now = 0;
  const due: { at: number; run: () => void }[] = [];
  return {
    now: () => now,
    later: (run: () => void, ms: number) =>
      void due.push({ at: now + ms, run }),
    pass(ms: number) {
      const end = now + ms;
      for (;;) {
        const next = due
          .filter(({ at }) => at <= end)
          .sort((a, b) => a.at - b.at)[0];
        if (!next) break;
        due.splice(due.indexOf(next), 1);
        now = next.at;
        next.run();
      }
      now = end;
    },
  };
}
const rows = (...ids: string[]): Row[] => ids.map((id) => ({ id }));
const ids = (list: Row[]) => list.map(({ id }) => id).join("");
const list = rows("a", "b", "c", "d");
function leaving(still = false) {
  const time = clock();
  const motion = new Leaving<Row>(
    (row) => row.id,
    () => still,
    time,
  );
  // Every state the row passes through, with when it came.
  const steps: [string, number][] = [];
  motion.subscribe(() => {
    const phase = motion.of("b")?.phase ?? "none";
    if (steps.at(-1)?.[0] !== phase) steps.push([phase, time.now()]);
  });
  return {
    time,
    motion,
    steps,
    start: (id = "b", options?: { struck?: boolean; late?: number }) =>
      motion.start(
        list.find((row) => row.id === id)!,
        list,
        options,
      ),
  };
}

test("an answer that comes at once still shows the line drawn to its end, then the wipe", () => {
  const { time, motion, steps, start } = leaving();
  start();
  motion.answer("b", { leaves: true });
  time.pass(2000);
  assert.deepEqual(steps, [
    ["drawing", 0],
    ["wiping", 280],
    ["closing", 620],
    ["gone", 860],
  ]);
});

test("a slow answer is awaited for as long as it takes", () => {
  const { time, motion, steps, start } = leaving();
  start();
  time.pass(60_000);
  assert.deepEqual(
    steps,
    [
      ["drawing", 0],
      ["waiting", 280],
    ],
    "no timer ends it",
  );
  motion.answer("b", { leaves: true });
  time.pass(1000);
  assert.deepEqual(steps.slice(2), [
    ["wiping", 60_000],
    ["closing", 60_340],
    ["gone", 60_580],
  ]);
});

test("one its agent takes later says why before it is wiped", () => {
  const { time, motion, steps, start } = leaving();
  start();
  time.pass(500);
  motion.answer("b", { leaves: true, why: "On screen in Codex" });
  assert.deepEqual(motion.of("b"), {
    phase: "saying",
    struck: true,
    late: 0,
    why: "On screen in Codex",
  });
  time.pass(1100);
  assert.deepEqual(
    [motion.of("b")!.phase, motion.of("b")!.why],
    ["wiping", "On screen in Codex"],
    "wiped with the row",
  );
  time.pass(3000);
  assert.deepEqual(steps.slice(2), [
    ["saying", 500],
    ["wiping", 1500],
    ["closing", 1840],
    ["gone", 2080],
  ]);
});

test("one that is not archived stands again as it was", () => {
  for (const quick of [true, false]) {
    const { time, motion, steps, start } = leaving();
    start();
    if (!quick) time.pass(900);
    motion.answer("b", { leaves: false, why: "Couldn’t do that right now." });
    time.pass(2000);
    const at = quick ? 280 : 900;
    assert.deepEqual(steps.slice(quick ? 1 : 2), [
      ["undoing", at],
      ["none", at + TIMES.draw],
    ]);
    assert.equal(ids(motion.shown(list)), "abcd");
  }
});

test("a list read while a row is struck changes nothing about it", () => {
  const { time, motion, start } = leaving();
  start();
  time.pass(300);
  // The computer's list is without it before the answer is here: it stays in its place until it is wiped.
  assert.equal(ids(motion.shown(rows("a", "c", "d"))), "abcd");
  assert.equal(
    ids(motion.shown(rows("n", "a", "c", "d"))),
    "nabcd",
    "under the row it stood under",
  );
  assert.equal(ids(motion.shown(rows("c", "d"))), "cbd", "or at its place");
  assert.equal(
    ids(motion.shown(list)),
    "abcd",
    "once, where the list still has it",
  );
  assert.equal(motion.of("b")!.phase, "waiting");
});

test("one the list never had is struck where it is shown, and gets no row", () => {
  const { time, motion } = leaving();
  motion.start({ id: "x" }, list);
  assert.equal(motion.of("x")!.phase, "drawing", "the title of its own page");
  assert.equal(ids(motion.shown(list)), "abcd");
  motion.answer("x", { leaves: true });
  time.pass(5000);
  assert.equal(motion.of("x"), undefined);
});

test("a wiped row does not come back with a list that was read before", () => {
  const { time, motion, start } = leaving();
  const shows = (now: Row[]) => (motion.seen(now), ids(motion.shown(now)));
  start();
  motion.answer("b", { leaves: true });
  time.pass(900);
  assert.equal(shows(list), "acd", "the list still names it");
  time.pass(2000);
  assert.equal(shows(rows("a", "c", "d")), "acd");
  time.pass(500);
  assert.equal(shows(list), "acd", "an older list, read late");
  assert.equal(shows(rows("a", "c", "d")), "acd");
  time.pass(4000);
  assert.equal(
    shows(list),
    "abcd",
    "back for good: something new came into it",
  );
});

test("a list that names it for long means it", () => {
  const { time, motion, start } = leaving();
  start();
  motion.answer("b", { leaves: true });
  for (let n = 0; n < 40; n += 1) {
    motion.seen(list);
    time.pass(1000);
  }
  assert.equal(ids(motion.shown(list)), "abcd");
});

test("two at once each go their own way, and one that goes along starts a little later", () => {
  const { time, motion, start } = leaving();
  start("b");
  start("c", { late: 40 });
  start("d");
  time.pass(290);
  assert.deepEqual(
    ["b", "c", "d"].map((id) => motion.of(id)!.phase),
    ["waiting", "drawing", "waiting"],
  );
  motion.answer("d", { leaves: false });
  motion.answer("b", { leaves: true });
  time.pass(100);
  assert.deepEqual(
    ["b", "c", "d"].map((id) => motion.of(id)!.phase),
    ["wiping", "waiting", "undoing"],
  );
  // All but one are out of the list by now: each keeps its place.
  assert.equal(ids(motion.shown(rows("a"))), "abcd");
});

test("one archived again after it was restored runs anew", () => {
  const { time, motion, steps, start } = leaving();
  start();
  motion.answer("b", { leaves: true });
  time.pass(900);
  motion.expect("b");
  assert.equal(ids(motion.shown(list)), "abcd");
  assert.equal(motion.comes("b"), true);
  motion.came("b");
  assert.equal(motion.comes("b"), false, "written once");
  steps.length = 0;
  start();
  motion.answer("b", { leaves: true });
  time.pass(900);
  assert.deepEqual(
    steps.map(([phase]) => phase),
    ["drawing", "wiping", "closing", "gone"],
  );
});

test("a restored row is not struck: it waits and is wiped, or stays", () => {
  const { time, motion, steps, start } = leaving();
  start("b", { struck: false });
  time.pass(700);
  motion.answer("b", { leaves: true });
  time.pass(1000);
  assert.deepEqual(steps, [
    ["waiting", 0],
    ["wiping", 700],
    ["closing", 1040],
    ["gone", 1280],
  ]);
  start("c", { struck: false });
  motion.answer("c", { leaves: false, why: "Open Codex to restore it" });
  assert.equal(motion.of("c"), undefined);
});

test("without motion it is struck at once and fades", () => {
  const { time, motion, steps, start } = leaving(true);
  start();
  time.pass(0);
  assert.equal(motion.of("b")!.phase, "waiting");
  motion.answer("b", { leaves: true });
  time.pass(1000);
  assert.deepEqual(steps.slice(1), [
    ["waiting", 0],
    ["wiping", 0],
    ["closing", 200],
    ["gone", 200],
  ]);
});
