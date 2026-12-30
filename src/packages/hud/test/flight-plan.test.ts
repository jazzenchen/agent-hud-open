import { test } from "node:test";
import assert from "node:assert/strict";
import { easeInOut } from "../src/scene/flight-math.ts";
import { stillStory, story } from "../src/scene/flight-plan.ts";
import { STORY } from "../src/scene/flight-steps.ts";
import { FlightQueue, type HUDFlight } from "../src/scene/flight-queue.ts";
import {
  dockRoute,
  measure,
  notchRoute,
  notchStage,
  type Cubic,
  type Point,
} from "../src/scene/flight-route.ts";

const flight = (patch: Partial<HUDFlight> = {}): HUDFlight => ({
  lane: "claude:a|codex:b",
  from: "claude",
  to: "codex",
  fromLeft: true,
  arrives: false,
  falls: false,
  ...patch,
});

const command = (sequence: number, patch: Partial<HUDFlight> = {}) => ({
  sequence,
  at: 0,
  flight: flight(patch),
});

test("opposite directions leave together, identical flights depart 300 ms apart", () => {
  const queue = new FlightQueue()
    .add([
      command(1),
      command(2),
      command(3, { from: "codex", to: "claude", fromLeft: false }),
      command(4, { held: "a" }),
    ])
    .launch(100);
  assert.deepEqual(
    queue.active.map((r) => r.id),
    [1, 3],
  );
  assert.equal(queue.nextTime(), 400);
  assert.equal(queue.launch(399), queue);
  const next = queue.launch(400);
  assert.deepEqual(
    next.active.map((r) => r.id),
    [1, 3, 2],
  );
  assert.equal(next.nextTime(), 700);
  assert.equal(next.launch(700).active[3].flight.held, "a");
  assert.equal(queue.active[0].left, queue.active[1].left);
  assert.notEqual(queue.active[0].track, queue.active[1].track);
});

test("six flights at a time, each landing releases only its own place", () => {
  const all = Array.from({ length: 8 }, (_, i) =>
    command(i + 1, { from: "agent" + i, held: "m" + i }),
  );
  let q = new FlightQueue().add(all).launch(0);
  assert.equal(q.active.length, 6);
  assert.equal(q.nextTime(), Infinity);
  assert.equal(new Set(q.active.map((r) => r.left)).size, 6);
  q = q.finish(4).launch(99);
  assert.equal(q.active.length, 6);
  assert.equal(q.active.at(-1)?.id, 7);
  assert.equal(new Set(q.active.map((r) => r.track)).size, 6);
  assert.equal(q.active.at(-1)?.flight.held, "m6");
  for (const id of [1, 2, 3, 5, 6, 7]) q = q.finish(id);
  assert.ok(q.busy);
  assert.equal(q.launch(900).finish(8).busy, false);
});

test("concurrent trips separate even across a long dock or notch", () => {
  const a = { x: 50, y: 60 },
    b = { x: 450, y: 60 };
  const y = (start: Point, end: Point, track: number) =>
    Math.max(
      ...dockRoute(start, end, "top", undefined, 16, track)
        .flat()
        .map((p) => p.y),
    );
  assert.ok(y(a, b, 0) > y(b, a, 1));
  const strip = { x: 120, y: 0, width: 240, height: 36 };
  const one = notchStage(strip),
    two = notchStage(strip, { left: 1, right: 0, track: 1 });
  assert.equal(one.right.x, two.right.x);
  assert.ok(two.left.x < one.left.x - one.bot && two.dip > one.dip);
});

const unit = (point: Point) => {
  const size = Math.hypot(point.x, point.y);
  return { x: point.x / size, y: point.y / size };
};
/** At every join the outgoing direction carries on the incoming one. */
const assertSmooth = (route: readonly Cubic[]) => {
  for (let index = 1; index < route.length; index++) {
    const [, , c, d] = route[index - 1];
    const [a, b] = route[index];
    assert.deepEqual(d, a, "segments meet");
    const incoming = unit({ x: d.x - c.x, y: d.y - c.y });
    const outgoing = unit({ x: b.x - a.x, y: b.y - a.y });
    assert.ok(
      incoming.x * outgoing.x + incoming.y * outgoing.y > 0.999,
      `join ${index} keeps its heading`,
    );
  }
};
const points = (route: readonly Cubic[]) => {
  const measured = measure(route);
  return Array.from(
    { length: 201 },
    (_, index) => measured.at(index / 200).point,
  );
};

test("two marks 64 points apart on a right dock get a long loop out into the screen", () => {
  const start = { x: 260, y: 120 };
  const end = { x: 260, y: 184 };
  const route = dockRoute(start, end, "right", { width: 300, height: 400 });
  assert.equal(route.length, 5, "five curves round an ellipse");
  assert.deepEqual(route[0][0], start);
  assert.deepEqual(route.at(-1)![3], end);
  assertSmooth(route);
  const { length } = measure(route);
  assert.ok(length >= 250, `${length} is long enough to be seen`);
  const leftmost = Math.min(...points(route).map((point) => point.x));
  assert.ok(
    leftmost < 260 - 120,
    `it reaches ${260 - leftmost} points into the screen`,
  );
  assert.ok(
    points(route).every((point) => point.x <= 260 + 1),
    "it never goes behind the dock",
  );
});

test("the route turns evenly, with no sharp bend anywhere", () => {
  for (const [start, end] of [
    [
      { x: 260, y: 120 },
      { x: 260, y: 184 },
    ],
    [
      { x: 260, y: 120 },
      { x: 260, y: 120 },
    ],
    [
      { x: 260, y: 40 },
      { x: 260, y: 360 },
    ],
  ] as const) {
    const measured = measure(dockRoute(start, end, "right"));
    const turns: number[] = [];
    let previous = measured.at(0).angle;
    for (let index = 1; index <= 100; index++) {
      const { angle } = measured.at(index / 100);
      let turn = Math.abs(angle - previous) % 360;
      if (turn > 180) turn = 360 - turn;
      turns.push(turn);
      previous = angle;
    }
    const mean = turns.reduce((sum, turn) => sum + turn, 0) / turns.length;
    const sharpest = Math.max(...turns);
    assert.ok(sharpest < mean * 2.6, `sharpest ${sharpest} vs mean ${mean}`);
  }
});

test("marks far apart get one bow; a narrow window shrinks the loop to fit", () => {
  const far = dockRoute({ x: 20, y: 400 }, { x: 20, y: 40 }, "left", {
    width: 300,
    height: 600,
  });
  assert.equal(far.length, 3, "half an ellipse");
  assertSmooth(far);
  const deepest = Math.max(...points(far).map((point) => point.x));
  assert.ok(
    deepest > 100 && deepest < 20 + 140,
    `bows ${deepest - 20} points in`,
  );

  const narrow = { width: 140, height: 400 };
  const route = dockRoute(
    { x: 120, y: 100 },
    { x: 120, y: 160 },
    "right",
    narrow,
    16,
  );
  assertSmooth(route);
  for (const point of points(route)) {
    assert.ok(
      point.x >= 16 && point.x <= narrow.width - 16 + 0.01,
      `x ${point.x} stays inside`,
    );
    assert.ok(
      point.y >= 16 && point.y <= narrow.height - 16,
      `y ${point.y} stays inside`,
    );
  }
});

test("around the notch the robots sit in wings at its sides and the route dips under it", () => {
  const stage = notchStage({ x: 400, y: 0, width: 200, height: 32 });
  assert.equal(stage.bot, 22);
  assert.deepEqual(stage.wings.left, { x: 352, width: 84 });
  assert.deepEqual(stage.wings.right, { x: 564, width: 84 });
  // Each wing reaches under the notch past the notch's rounded corner (and
  // its own inner corner), so no background shows where they meet.
  const reach = stage.radius * 2 + stage.flare;
  assert.ok(stage.wings.left.x + stage.wings.left.width >= 400 + reach);
  assert.ok(stage.wings.right.x <= 600 - reach);
  assert.deepEqual(stage.left, { x: 380, y: 16 });
  assert.deepEqual(stage.right, { x: 620, y: 16 });
  const route = notchRoute({ x: 380, y: 46 }, { x: 620, y: 46 }, stage.dip);
  assertSmooth(route);
  const lowest = Math.max(...points(route).map((point) => point.y));
  assert.ok(lowest > 32 + 20, `${lowest} passes under the notch`);
  assert.ok(
    Math.abs(lowest - stage.dip) < 2,
    `${lowest} reaches the dip ${stage.dip}`,
  );
});

const translate = (frame: Keyframe) => {
  const [x, y] = String(frame.translate).split(" ").map(parseFloat);
  return { x, y };
};
const offsets = (frames: Keyframe[]) =>
  frames.map((frame) => frame.offset as number);
const assertOrdered = (name: string, frames: Keyframe[]) => {
  const list = offsets(frames);
  assert.deepEqual(
    list,
    [...list].sort((a, b) => a - b),
    `${name} offsets only grow`,
  );
  assert.ok(
    list.every((offset) => offset >= 0 && offset <= 1),
    `${name} offsets lie in 0…1`,
  );
};

test("the story packs, folds, flies nose first, unfolds and delivers", () => {
  const start = { x: 262, y: 120 };
  const end = { x: 262, y: 184 };
  const window = { width: 300, height: 400 };
  const route = dockRoute(start, end, "right", window);
  const told = story({
    route,
    from: { x: 284, y: 120 },
    to: { x: 284, y: 184 },
    falls: false,
  });
  assert.equal(told.takeoff, STORY.pack + STORY.fold);
  assert.equal(told.landing, told.takeoff + STORY.fly);
  assert.equal(told.length, told.landing + STORY.unfold + STORY.deliver);
  for (const [name, frames] of Object.entries({
    move: told.move,
    turn: told.turn,
    shape: told.shape,
    pop: told.pop,
    flap: told.flap,
    folds: told.folds,
    letter: told.letter,
  }))
    assertOrdered(name, frames);
  for (const frame of told.move) {
    const { x, y } = translate(frame);
    assert.ok(
      x >= 0 && x <= window.width && y >= 0 && y <= window.height,
      `${x},${y} inside`,
    );
  }
  assert.deepEqual(translate(told.move[0]), start);
  assert.deepEqual(translate(told.move.at(-1)!), end);
  assert.ok(told.move.length >= 26, "the flight is sampled finely");
  assert.equal(
    told.letter.at(-1)?.translate,
    "284px 184px",
    "the letter ends in the receiver's mark",
  );
  assert.equal(
    told.shape.at(-1)?.clipPath,
    told.shape[0].clipPath,
    "an envelope again at the end",
  );
  assert.ok(
    told.dashes.length >= 20,
    `${told.dashes.length} dashes mark the way`,
  );
  for (const dash of told.dashes) assertOrdered("dash", dash.frames);
});

test("a refused plane falls from halfway and bursts open; reduced motion only shows envelopes", () => {
  const route = dockRoute({ x: 262, y: 120 }, { x: 262, y: 184 }, "right", {
    width: 300,
    height: 400,
  });
  const fell = story({
    route,
    from: { x: 284, y: 120 },
    to: { x: 284, y: 184 },
    falls: true,
  });
  assertOrdered("move", fell.move);
  assertOrdered("letter", fell.letter);
  assert.equal(fell.length, fell.landing + STORY.fall);
  assert.equal(fell.pop.at(-1)?.opacity, 0, "fades out where it fell");
  const halfway = measure(route).at(0.5).point;
  const before = translate(fell.move.at(-4)!);
  assert.ok(
    Math.hypot(before.x - halfway.x, before.y - halfway.y) < 1,
    "falls from halfway",
  );
  assert.ok(translate(fell.move.at(-1)!).y > before.y + 40, "and drops");

  const still = stillStory(false);
  assert.deepEqual(
    still.first.map((frame) => frame.opacity),
    [0, 0, 1, 1, 0, 0],
  );
  assert.equal(
    Math.max(...still.second.map((frame) => frame.opacity as number)),
    1,
  );
  const refused = stillStory(true);
  assert.equal(
    Math.max(...refused.second.map((frame) => frame.opacity as number)),
    0,
  );
});

const number = (value: unknown) => Number.parseFloat(String(value));
/** How each part stands at `offset` of a story, between its keyframes. */
const between = (
  frames: Keyframe[],
  offset: number,
  read: (frame: Keyframe) => number,
) => {
  const next = frames.findIndex((frame) => frame.offset! >= offset);
  const [a, b] = [frames[Math.max(0, next - 1)], frames[next]];
  const span = b.offset! - a.offset!;
  const share = span > 0 ? (offset - a.offset!) / span : 1;
  return read(a) + (read(b) - read(a)) * share;
};

test("one that was not taken turns round in place, flies nose first and upright, and goes into the bubble", () => {
  const bounds = { width: 300, height: 500 };
  const into = { x: 284, y: 80 };
  const beside = { x: 262, y: 80 };
  for (const [from, to] of [
    [184, 330],
    [330, 184],
    [184, 248],
  ]) {
    const start = { x: 262, y: from };
    const end = { x: 262, y: to };
    const back = dockRoute(end, beside, "right", bounds);
    const told = story({
      route: dockRoute(start, end, "right", bounds),
      from: { x: 284, y: from },
      to: { x: 284, y: to },
      falls: false,
      home: { into, route: back },
    });
    const name = `${from} to ${to}`;
    for (const part of ["move", "turn", "mirror", "shape", "pop"] as const)
      assertOrdered(`${name} ${part}`, told[part]);
    for (const part of ["flap", "folds", "pocket", "letter"] as const)
      assertOrdered(`${name} ${part}`, told[part]);
    assert.equal(
      told.length,
      told.landing + STORY.turn + STORY.home + STORY.tuck,
    );

    // It stays beside the receiver while it turns round.
    const at = (time: number) => time / told.length;
    const x = (frame: Keyframe) => translate(frame).x;
    const y = (frame: Keyframe) => translate(frame).y;
    for (const time of [told.landing, told.landing + STORY.turn]) {
      const offset = at(time);
      assert.ok(Math.abs(between(told.move, offset, x) - end.x) < 1.5, name);
      assert.ok(Math.abs(between(told.move, offset, y) - end.y) < 1.5, name);
    }
    // The drawing flips over, so it turns less than half round.
    const flips = told.mirror.map((frame) => number(frame.scale));
    assert.equal(flips[0], flips[1]);
    assert.equal(flips.at(-1), -flips[0]);
    const turned = (frame: Keyframe) => number(frame.rotate);
    const spin =
      between(told.turn, at(told.landing + STORY.turn), turned) -
      between(told.turn, at(told.landing), turned);
    assert.ok(Math.abs(spin) < 120, `${name} spins ${spin}`);

    // On its way home its nose points where it flies: half a turn from the
    // drawing's own heading when mirrored.
    const way = measure(back);
    const flipped = flips.at(-1)! < 0;
    const home = told.turn.filter(
      (frame) =>
        frame.offset! > at(told.landing + STORY.turn) + 1e-4 &&
        frame.offset! < at(told.length - STORY.tuck),
    );
    assert.ok(home.length > 20);
    for (const frame of home) {
      const time =
        (frame.offset! * told.length - told.landing - STORY.turn) / STORY.home;
      const { angle } = way.at(easeInOut(time));
      const nose = turned(frame) + (flipped ? 180 : 0);
      const off = (((nose - angle) % 360) + 540) % 360;
      assert.ok(Math.abs(off - 180) < 2, `${name}: ${nose} for ${angle}`);
    }
    // Into the bubble: the last thing seen of it, still a plane.
    const last = translate(told.move.at(-1)!);
    assert.deepEqual([last.x, last.y], [into.x, into.y]);
    assert.equal(told.pop.at(-1)?.opacity, 0);
    assert.equal(told.folds.at(-1)?.opacity, 1);
    assert.equal(told.letter.at(-1)?.opacity, 0, "no letter is delivered");
  }
});

test("one that waits where it was flies straight into the bubble", () => {
  const route = dockRoute({ x: 262, y: 300 }, { x: 262, y: 80 }, "right");
  const told = story({
    route,
    from: { x: 284, y: 300 },
    to: { x: 284, y: 80 },
    falls: false,
    home: { into: { x: 284, y: 80 } },
  });
  assertOrdered("move", told.move);
  assert.equal(told.length, told.landing + STORY.tuck);
  const flips = new Set(told.mirror.map((frame) => frame.scale));
  assert.equal(flips.size, 1, "it never turns round");
  assert.deepEqual(translate(told.move.at(-1)!), { x: 284, y: 80 });
});
