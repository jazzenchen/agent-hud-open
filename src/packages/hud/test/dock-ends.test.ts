import { test } from "node:test";
import assert from "node:assert/strict";
import type { IslandEvent } from "@agent-hud/protocol";
import { session as makeSession } from "@agent-hud/protocol/test-fixtures";
import {
  dockEnds,
  endAnchor,
  endBadge,
  ringPath,
} from "../src/ends/end-geometry.ts";
import {
  dropMessages,
  mergeEnds,
  emptyEnds,
  fadeOldest,
  keepUnseen,
  keepWaiting,
  parkCard,
  TAIL_LIMIT,
} from "../src/ends/end-queue.ts";
import { simplePanelRect } from "../src/scene/simple-panel.ts";

const screen = { width: 1600, height: 1000 };
const marks = {
  mark: 30,
  padding: { top: 0, right: 0, bottom: 0, left: 0 },
};
const both = { head: 1, tail: 1 };

test("an end is a circle as thick as the dock, its number in a badge on the edge", () => {
  const strip = { x: 700, y: 960, width: 200, height: 40 };
  const ends = dockEnds(
    strip,
    "bottom",
    { mode: "simple", simpleSize: 26 },
    marks,
    screen,
    {
      head: 3,
      tail: 12,
    },
  );
  assert.equal(ends.head.width, ends.head.height);
  assert.equal(ends.tail.width, ends.thick);
  assert.equal(endBadge(26, 1).label, "1");
  assert.equal(endBadge(26, 120).label, "99+");
  // The badge sits on the circle's top-right edge.
  assert.ok(endBadge(26, 1).x > 13 && endBadge(26, 1).y < 13);
});

test("on a bottom dock the head sits before the first mark, the tail after the last", () => {
  const strip = { x: 700, y: 960, width: 200, height: 40 };
  const ends = dockEnds(
    strip,
    "bottom",
    { mode: "simple", simpleSize: 26 },
    marks,
    screen,
    both,
  );
  assert.ok(ends.head.x + ends.head.width <= strip.x - 6);
  assert.ok(ends.tail.x >= strip.x + strip.width + 6);
  // Centred across the dock's panel.
  const panel = simplePanelRect(strip, "bottom");
  assert.equal(ends.head.y + ends.head.height / 2, panel.y + panel.height / 2);
  assert.deepEqual(ends.wings, { head: 0, tail: 0 });
});

test("on a side dock the head is above and the tail below, standing upright", () => {
  const strip = { x: 1560, y: 400, width: 40, height: 200 };
  const ends = dockEnds(
    strip,
    "right",
    { mode: "simple", simpleSize: 26 },
    marks,
    screen,
    both,
  );
  assert.ok(ends.head.y + ends.head.height <= strip.y - 6);
  assert.ok(ends.tail.y >= strip.y + strip.height + 6);
  assert.equal(ends.head.height, ends.head.width);
});

test("a dock against the screen's start keeps both ends after it, head first", () => {
  const strip = { x: 0, y: 960, width: 200, height: 40 };
  const ends = dockEnds(
    strip,
    "bottom",
    { mode: "simple", simpleSize: 26 },
    marks,
    screen,
    both,
  );
  assert.ok(ends.head.x >= strip.width);
  assert.ok(ends.tail.x > ends.head.x + ends.head.width);
});

test("a dock against the screen's end keeps both ends before it, head first", () => {
  const strip = { x: 1400, y: 960, width: 200, height: 40 };
  const ends = dockEnds(
    strip,
    "bottom",
    { mode: "simple", simpleSize: 26 },
    marks,
    screen,
    both,
  );
  assert.ok(ends.tail.x + ends.tail.width <= strip.x);
  assert.ok(ends.head.x + ends.head.width < ends.tail.x);
});

test("a Simple dock's ends are as thick as its row of rings, on its ring column", () => {
  const rings = {
    logo: 14,
    mark: 26,
    gap: 6,
    padding: { top: 5, right: 12, bottom: 5, left: 6 },
  };
  const config = { mode: "simple" as const, simpleSize: 26 };
  const bottom = { x: 700, y: 961, width: 200, height: 39 };
  const ends = dockEnds(bottom, "bottom", config, rings, screen, both);
  assert.equal(ends.thick, 36);
  assert.equal(ends.tail.y, 961);
  // A side edge's panel is wider with its numbers; the circle stays the same.
  const right = { x: 1520, y: 400, width: 80, height: 200 };
  const side = dockEnds(right, "right", config, rings, screen, both);
  assert.equal(side.thick, 36);
  assert.equal(side.head.x + side.head.width / 2, 1520 + 6 + 13);
});

test("the notch grows sideways only for the ends that show, holding them inside", () => {
  const strip = { x: 700, y: 0, width: 200, height: 32 };
  const ends = dockEnds(
    strip,
    "top",
    { mode: "notch", simpleSize: 26, mergesBubbles: true },
    marks,
    screen,
    {
      head: 0,
      tail: 3,
    },
  );
  assert.equal(ends.wings.head, 0);
  assert.ok(ends.wings.tail > ends.tail.width);
  assert.ok(ends.tail.x > strip.x + strip.width);
  assert.ok(
    ends.tail.x + ends.tail.width < strip.x + strip.width + ends.wings.tail,
  );
  assert.ok(ends.tail.y > 0 && ends.tail.y + ends.tail.height < 32);
  assert.deepEqual(ends.reach, ends.wings);
});

test("unmerged, the notch keeps its size and each end is a bubble beside it", () => {
  const strip = { x: 700, y: 0, width: 200, height: 32 };
  const ends = dockEnds(
    strip,
    "top",
    { mode: "notch", simpleSize: 26 },
    marks,
    screen,
    { head: 1, tail: 2, held: 1, clip: 1 },
  );
  assert.deepEqual(ends.wings, { head: 0, tail: 0 });
  // Clear of the notch's shoulders, and of each other.
  assert.equal(ends.head.x + ends.head.width, strip.x - 8 - 6);
  assert.equal(ends.tail.x, strip.x + strip.width + 8 + 6);
  assert.equal(ends.held.x + ends.held.width, ends.head.x - 6);
  assert.equal(ends.clip.x, ends.tail.x + ends.tail.width + 6);
  // Centred on the notch's row.
  assert.equal(ends.head.y + ends.head.height / 2, 16);
  // A flight's robots stand outside them.
  assert.equal(ends.reach.head, strip.x - ends.held.x);
  assert.equal(
    ends.reach.tail,
    ends.clip.x + ends.clip.width - (strip.x + strip.width),
  );
});

const simple = { mode: "simple" as const, simpleSize: 26 };
const touches = (a: { x: number; width: number }, b: typeof a) =>
  a.x < b.x + b.width && b.x < a.x + a.width;

test("messages not delivered sit past the requests, or in their place", () => {
  const strip = { x: 700, y: 960, width: 200, height: 40 };
  const place = (counts: { head: number; tail: number; held: number }) =>
    dockEnds(strip, "bottom", simple, marks, screen, counts);
  const shown = place({ head: 1, tail: 1, held: 2 });
  assert.equal(shown.held.x + shown.held.width, shown.head.x - 6);
  const alone = place({ head: 0, tail: 1, held: 2 });
  assert.deepEqual(alone.held, shown.head);
  // Where a plane flies before there is one to show.
  assert.deepEqual(place({ head: 0, tail: 1, held: 0 }).held, alone.held);
  // The other ends stay where they were.
  const without = dockEnds(strip, "bottom", simple, marks, screen, both);
  assert.deepEqual([shown.head, shown.tail], [without.head, without.tail]);
  const upright = dockEnds(
    { x: 1560, y: 400, width: 40, height: 200 },
    "right",
    simple,
    marks,
    screen,
    { head: 1, tail: 1, held: 1 },
  );
  assert.equal(upright.held.y + upright.held.height, upright.head.y - 6);
});

test("without room for both before the dock, every end goes after it", () => {
  // Room for the requests alone, not for the messages past them as well.
  const thick = dockEnds(
    { x: 700, y: 960, width: 200, height: 40 },
    "bottom",
    simple,
    marks,
    screen,
    both,
  ).thick;
  const strip = { x: thick + 10, y: 960, width: 200, height: 40 };
  const place = (held: number) =>
    dockEnds(strip, "bottom", simple, marks, screen, {
      head: 1,
      tail: 1,
      clip: 1,
      held,
    });
  assert.ok(place(0).head.x < strip.x, "the requests alone fit");
  const ends = place(1);
  const order = [ends.head, ends.held, ends.tail, ends.clip];
  assert.ok(ends.head.x >= strip.x + strip.width);
  for (let index = 1; index < order.length; index++)
    assert.equal(
      order[index].x,
      order[index - 1].x + order[index - 1].width + 6,
    );
});

test("against the screen's end, no end covers another", () => {
  const strip = { x: 1400, y: 960, width: 200, height: 40 };
  for (const head of [0, 1])
    for (const tail of [0, 1]) {
      const ends = dockEnds(strip, "bottom", simple, marks, screen, {
        head,
        tail,
        held: 1,
        clip: 1,
      });
      const shown = [
        ends.held,
        ends.clip,
        ...(head ? [ends.head] : []),
        ...(tail ? [ends.tail] : []),
      ];
      for (const [index, end] of shown.entries()) {
        assert.ok(end.x + end.width <= strip.x, `${head} ${tail}`);
        for (const other of shown.slice(index + 1))
          assert.ok(!touches(end, other), `${head} ${tail}`);
      }
    }
});

test("the notch grows for the messages not delivered, outward of the requests", () => {
  const strip = { x: 700, y: 0, width: 200, height: 32 };
  const place = (head: number, held: number) =>
    dockEnds(
      strip,
      "top",
      { ...simple, mode: "notch", mergesBubbles: true },
      marks,
      screen,
      {
        head,
        tail: 0,
        held,
      },
    );
  const two = place(1, 3);
  assert.ok(two.held.x + two.held.width < two.head.x);
  assert.ok(two.head.x + two.head.width < strip.x);
  assert.ok(two.held.x > strip.x - two.wings.head);
  const one = place(0, 3);
  assert.deepEqual(one.held, place(1, 0).head);
  assert.equal(one.wings.head, place(1, 0).wings.head);
  assert.equal(place(0, 0).wings.head, 0);
});

test("a card from an end centres on it along the dock", () => {
  const rect = { x: 100, y: 960, width: 40, height: 26 };
  assert.equal(endAnchor(rect, "bottom"), 120);
  assert.equal(endAnchor(rect, "left"), 973);
});

test("the fade ring runs the pill's whole outline", () => {
  const { d, length } = ringPath(40, 20, 0);
  assert.ok(d.startsWith("M20 0"));
  // Two straight sides of 20 and a full circle of radius 10.
  assert.ok(Math.abs(length - (40 + 2 * Math.PI * 10)) < 1e-9);
});

const message = (id: string): IslandEvent => ({
  id,
  kind: "completion",
  at: "2026-11-05T10:00:00Z",
  source: "claude",
});

test("a request parks once in the head, in the order it parked", () => {
  let ends = parkCard(emptyEnds, { type: "request", id: "a" });
  ends = parkCard(ends, { type: "request", id: "b" });
  ends = parkCard(ends, { type: "request", id: "a" });
  assert.deepEqual(ends.head, ["a", "b"]);
});

test("the tail keeps messages newest first and lets the oldest go", () => {
  let ends = emptyEnds;
  for (const id of ["1", "2", "3"])
    ends = parkCard(ends, { type: "news", id, at: "", event: message(id) });
  assert.deepEqual(
    ends.tail.map((item) => item.id),
    ["3", "2", "1"],
  );
  ends = fadeOldest(ends);
  assert.deepEqual(
    ends.tail.map((item) => item.id),
    ["3", "2"],
  );
  ends = dropMessages(ends, ["3"]);
  assert.deepEqual(
    ends.tail.map((item) => item.id),
    ["2"],
  );
  assert.equal(fadeOldest(emptyEnds), emptyEnds);
});

test("the tail holds at most its limit, dropping the oldest", () => {
  let ends = emptyEnds;
  for (let i = 0; i < TAIL_LIMIT + 5; i++)
    ends = parkCard(ends, {
      type: "news",
      id: String(i),
      at: "",
      event: message(String(i)),
    });
  assert.equal(ends.tail.length, TAIL_LIMIT);
  assert.equal(ends.tail[0].id, String(TAIL_LIMIT + 4));
});

const reply = (id: string, session: string, at: string): IslandEvent => ({
  id,
  kind: "completion",
  at,
  source: "codex",
  sessionId: session,
});

test("the tail keeps one reply per session, its newest", () => {
  const park = (ends: typeof emptyEnds, event: IslandEvent) =>
    parkCard(ends, { type: "news", id: event.id, at: event.at, event });
  let ends = park(emptyEnds, reply("a1", "a", "2026-12-16T10:00:00Z"));
  ends = park(ends, reply("b1", "b", "2026-12-16T10:01:00Z"));
  ends = park(ends, reply("a2", "a", "2026-12-16T10:02:00Z"));
  assert.deepEqual(
    ends.tail.map((item) => item.id),
    ["a2", "b1"],
  );
  // One that parks after a newer reply of its session is stale already.
  assert.equal(park(ends, reply("a0", "a", "2026-12-16T09:59:00Z")), ends);
  // Other news, and a reply that names no session, are each kept.
  ends = park(ends, message("x"));
  ends = park(ends, message("y"));
  assert.deepEqual(
    ends.tail.map((item) => item.id),
    ["y", "x", "a2", "b1"],
  );
});

test("screens that merge their tails keep one reply per session", () => {
  const item = (event: IslandEvent) => ({ id: event.id, at: event.at, event });
  const mine = {
    head: [],
    tail: [item(reply("a1", "a", "2026-12-16T10:00:00Z"))],
  };
  const theirs = {
    head: [],
    tail: [item(reply("a2", "a", "2026-12-16T10:02:00Z"))],
  };
  assert.deepEqual(
    mergeEnds(mine, theirs).tail.map((entry) => entry.id),
    ["a2"],
  );
});

test("a reply leaves the tail once its session is opened in its own app or begins a newer turn", () => {
  const turn = (id: string, session: string, turnId: string): IslandEvent => ({
    ...reply(id, session, "2026-12-16T10:00:00Z"),
    turnId,
  });
  const session = (
    id: string,
    turnId: string,
    turnStartedAt: string,
    replySeen?: boolean,
  ) =>
    makeSession(id, {
      updatedAt: turnStartedAt,
      liveFacts: {
        turnId,
        turnStartedAt,
        observedAt: turnStartedAt,
        lastEventAt: turnStartedAt,
        outcome: null,
        endedAt: null,
        limitedUntil: null,
        activity: null,
        requests: [],
      },
      replySeen,
    });
  const item = (event: IslandEvent) => ({ id: event.id, at: event.at, event });
  const ends = {
    head: [],
    tail: [
      item(turn("seen", "a", "t1")),
      item(turn("unseen", "b", "t1")),
      item(turn("moved-on", "c", "t1")),
      item(turn("unknown", "d", "t1")),
    ],
  };
  const sessions = [
    session("a", "t1", "2026-12-16T09:59:00Z", true),
    session("b", "t1", "2026-12-16T09:59:00Z", false),
    session("c", "t2", "2026-12-16T10:05:00Z"),
  ];
  assert.deepEqual(
    keepUnseen(ends, sessions).tail.map((entry) => entry.id),
    ["unseen", "unknown"],
  );
  // A turn the session's facts name but that began before the reply is no newer turn.
  const late = [session("c", "t0", "2026-12-16T09:00:00Z")];
  assert.equal(
    keepUnseen({ head: [], tail: [ends.tail[2]] }, late).tail.length,
    1,
  );
});

test("a request answered anywhere leaves the head", () => {
  const ends = { head: ["a", "b"], tail: [] };
  assert.deepEqual(keepWaiting(ends, ["b"]).head, ["b"]);
  assert.equal(keepWaiting(ends, ["a", "b", "c"]), ends);
});

test("a screen that starts late takes what the others hold, once each", () => {
  const mine = {
    head: ["a"],
    tail: [{ id: "2", at: "2026-11-05T10:00:02Z", event: message("2") }],
  };
  const theirs = {
    head: ["a", "b"],
    tail: [
      { id: "3", at: "2026-11-05T10:00:03Z", event: message("3") },
      { id: "2", at: "2026-11-05T10:00:02Z", event: message("2") },
      { id: "1", at: "2026-11-05T10:00:01Z", event: message("1") },
    ],
  };
  const merged = mergeEnds(mine, theirs);
  assert.deepEqual(merged.head, ["a", "b"]);
  assert.deepEqual(
    merged.tail.map((item) => item.id),
    ["3", "2", "1"],
  );
  assert.equal(mergeEnds(merged, theirs), merged);
});

test("the clipboard's end takes the tail's place, or sits past it, and the notch grows for both", () => {
  const strip = { x: 700, y: 960, width: 200, height: 40 };
  const config = { mode: "simple", simpleSize: 26 } as const;
  const alone = dockEnds(strip, "bottom", config, marks, screen, {
    head: 0,
    tail: 0,
    clip: 1,
  });
  assert.deepEqual(alone.clip, alone.tail);
  const after = dockEnds(strip, "bottom", config, marks, screen, {
    head: 0,
    tail: 2,
    clip: 1,
  });
  assert.equal(after.clip.x, after.tail.x + after.thick + 6);
  // Squeezed to the screen's right: the tail goes before the dock, and the
  // clipboard's end beyond the head.
  const right = { x: 1560, y: 960, width: 40, height: 40 };
  const squeezed = dockEnds(right, "bottom", config, marks, screen, {
    head: 1,
    tail: 1,
    clip: 1,
  });
  assert.ok(squeezed.clip.x + squeezed.thick <= squeezed.head.x - 6);
  const notch = { x: 700, y: 0, width: 200, height: 32 };
  const one = dockEnds(
    notch,
    "top",
    { mode: "notch", simpleSize: 26, mergesBubbles: true },
    marks,
    screen,
    {
      head: 0,
      tail: 1,
    },
  );
  const two = dockEnds(
    notch,
    "top",
    { mode: "notch", simpleSize: 26, mergesBubbles: true },
    marks,
    screen,
    {
      head: 0,
      tail: 1,
      clip: 1,
    },
  );
  assert.equal(two.wings.tail, one.wings.tail + two.thick + 6);
  assert.ok(two.clip.x + two.thick <= notch.x + notch.width + two.wings.tail);
});
