// A host's flight between two agents' marks, planned without a DOM: every
// keyframe of its story (an envelope packed beside the sender, folded into a
// paper plane, flown, unfolded beside the receiver and delivered), handed to
// Web Animations whole. Nothing here runs per frame.
import { flipped, flyHome, type Home } from "./flight-home.ts";
import {
  easeInOut,
  easeInOutInverse,
  fix,
  px,
  round,
  unwrap,
} from "./flight-math.ts";
import { measure, type Cubic, type Point } from "./flight-route.ts";
import { ENVELOPE, PLANE } from "./flight-shapes.ts";
import { STORY } from "./flight-steps.ts";

/** Every keyframe list of one flight's story, all on one clock (`length` ms). */
export interface Story {
  length: number;
  /** When the plane takes off and when it lands, turns round or falls, for
   * marks and robots. */
  takeoff: number;
  landing: number;
  /** The craft: where it is, which way it points, its outline, size and opacity. */
  move: Keyframe[];
  turn: Keyframe[];
  /** Drawn mirrored (setting off leftwards) or not; turning round flips it. */
  mirror: Keyframe[];
  shape: Keyframe[];
  pop: Keyframe[];
  /** The envelope's flap (open above, closed over the body, gone while it flies). */
  flap: Keyframe[];
  /** The plane's line drawing, shown while it flies; the folding paper under
   * it shows the rest of the time (one is the other's opposite). */
  folds: Keyframe[];
  /** The envelope's seams, gone while it folds into a plane and back. */
  pocket: Keyframe[];
  /** The letter: into the envelope beside the sender, out into the receiver. */
  letter: Keyframe[];
  /** The trail: short dashes along the route, each shown as the plane passes and fading after. */
  dashes: { translate: string; rotate: string; frames: Keyframe[] }[];
}

/** A flight's whole story. `start` and `end` are beside the sender's and the
 * receiver's marks (where the envelope sits), `from` and `to` the marks
 * themselves (where the letter comes from and goes to). */
export function story({
  route,
  from,
  to,
  falls,
  home,
  delay = 0,
}: {
  route: readonly Cubic[];
  from: Point;
  to: Point;
  falls: boolean;
  /** It ends in the bubble instead. */
  home?: Home;
  /** The robots' entrance around the notch. */
  delay?: number;
}): Story {
  const samples = 28;
  const measured = measure(route);
  const start = measured.at(0);
  const finish = measured.at(1);
  const packed = delay + STORY.pack;
  const takeoff = packed + STORY.fold;
  const flown = falls ? STORY.fly * 0.55 : STORY.fly;
  const landing = takeoff + flown;
  const unfolded = landing + STORY.unfold;
  const turned = landing + (home?.route ? STORY.turn : 0);
  const arrived = turned + (home?.route ? STORY.home : 0);
  const length = home
    ? arrived + STORY.tuck
    : falls
      ? landing + STORY.fall
      : unfolded + STORY.deliver;
  const o = (time: number) => fix(time / length);
  const takeoffAngle = unwrap(start.angle, 0);
  // A plane setting off leftwards is drawn mirrored, so the envelope folds
  // straight into it instead of spinning round first.
  const leftward = (angle: number) => Math.cos((angle * Math.PI) / 180) < 0;
  const mirrored = leftward(takeoffAngle);
  // How far the drawing is turned for a heading: the heading itself, or half
  // a turn less when mirrored, kept nearest to no turn at take-off.
  const lift = unwrap(takeoffAngle - (mirrored ? 180 : 0), 0) - takeoffAngle;
  const shown = (angle: number) => angle + lift;

  // In the air: time-even samples eased in and out, so the speed follows the
  // easing while every sample is placed by length along the route.
  const air: { offset: number; point: Point; angle: number }[] = [];
  let last = takeoffAngle;
  const reach = falls ? 0.5 : 1;
  for (let index = 0; index <= samples; index++) {
    const time = index / samples;
    const { point, angle } = measured.at(easeInOut(time) * reach);
    last = unwrap(angle, last);
    air.push({ offset: o(takeoff + flown * time), point, angle: last });
  }
  const rest = air[air.length - 1];
  const move: Keyframe[] = [
    { offset: 0, translate: px(start.point) },
    { offset: o(takeoff), translate: px(start.point) },
    ...air
      .slice(1)
      .map(({ offset, point }) => ({ offset, translate: px(point) })),
  ];
  const turn: Keyframe[] = [
    { offset: 0, rotate: "0deg" },
    { offset: o(packed), rotate: "0deg" },
    {
      offset: o(takeoff),
      rotate: `${round(shown(takeoffAngle))}deg`,
    },
    ...air.slice(1).map(({ offset, angle }) => ({
      offset,
      rotate: `${round(shown(angle))}deg`,
    })),
  ];
  const mirror: Keyframe[] = [
    { offset: 0, scale: flipped(mirrored) },
    { offset: o(landing), scale: flipped(mirrored) },
  ];
  const shape: Keyframe[] = [
    { offset: 0, clipPath: ENVELOPE },
    { offset: o(packed + STORY.fold * 0.3), clipPath: ENVELOPE },
    { offset: o(takeoff), clipPath: PLANE },
  ];
  const flap: Keyframe[] = [
    { offset: 0, scale: "1 -1", opacity: 1 },
    { offset: o(packed - 80), scale: "1 -1", opacity: 1 },
    { offset: o(packed + 120), scale: "1 1", opacity: 1 },
    { offset: o(packed + STORY.fold * 0.55), scale: "1 1", opacity: 0 },
  ];
  // The folding paper and the drawn plane hand over in 0.1 s once the paper
  // has the plane's outline, and back again before it unfolds.
  const handover = 100;
  const folds: Keyframe[] = [
    { offset: 0, opacity: 0 },
    { offset: o(takeoff - handover), opacity: 0 },
    { offset: o(takeoff), opacity: 1 },
  ];
  const pocket: Keyframe[] = [
    { offset: 0, opacity: 1 },
    { offset: o(packed + STORY.fold * 0.2), opacity: 1 },
    { offset: o(packed + STORY.fold * 0.5), opacity: 0 },
  ];
  const pop: Keyframe[] = [
    { offset: 0, scale: "0.3", opacity: 0 },
    { offset: o(delay + 220), scale: "1.08", opacity: 1 },
    { offset: o(delay + 320), scale: "1", opacity: 1 },
  ];
  const letter: Keyframe[] = [
    { offset: 0, translate: px(from), scale: "0.4", opacity: 0 },
    { offset: o(delay + 120), translate: px(from), scale: "0.55", opacity: 1 },
    {
      offset: o(packed - 40),
      translate: px(start.point),
      scale: "0.8",
      opacity: 1,
    },
    { offset: o(packed), translate: px(start.point), scale: "0.8", opacity: 0 },
  ];
  // A dash every 12 points of the way flown, behind the plane: shown as it
  // passes (the easing inverted: when the plane is there), gone 0.6 s later.
  const dashes: Story["dashes"] = [];
  const trail = (
    way: ReturnType<typeof measure>,
    reach: number,
    from: number,
    during: number,
  ) => {
    const count = Math.min(40, Math.floor((way.length * reach) / 12));
    for (let index = 1; index < count; index++) {
      const fraction = (index / count) * reach;
      const { point, angle } = way.at(fraction);
      const passes = from + during * easeInOutInverse(fraction / reach);
      dashes.push({
        translate: px(point),
        rotate: `${round(angle)}deg`,
        frames: [
          { offset: 0, opacity: 0 },
          { offset: o(passes), opacity: 0 },
          { offset: o(Math.min(length, passes + 60)), opacity: 0.8 },
          { offset: o(Math.min(length, passes + 650)), opacity: 0 },
          { offset: 1, opacity: 0 },
        ],
      });
    }
  };
  trail(measured, reach, takeoff, flown);
  if (home) {
    flyHome(
      { move, turn, mirror, shape, flap, folds, pocket, pop },
      home,
      { o, turned, arrived, samples },
      { heading: shown(rest.angle), mirrored },
    );
    if (home.route) trail(measure(home.route), 1, turned, STORY.home);
  } else if (falls) {
    // It noses down from halfway, bursts back into an open envelope and fades.
    const drop = (dx: number, dy: number) => ({
      x: rest.point.x + dx,
      y: rest.point.y + dy,
    });
    for (const [time, dx, dy, spin] of [
      [0.3, 6, 14, 50],
      [0.65, 4, 34, 110],
      [1, 0, 52, 150],
    ] as const) {
      move.push({
        offset: o(landing + STORY.fall * time),
        translate: px(drop(dx, dy)),
      });
      turn.push({
        offset: o(landing + STORY.fall * time),
        rotate: `${round(shown(rest.angle) + spin)}deg`,
      });
    }
    shape.push(
      { offset: o(landing + STORY.fall * 0.25 + handover), clipPath: PLANE },
      { offset: o(landing + STORY.fall * 0.7), clipPath: ENVELOPE },
      { offset: 1, clipPath: ENVELOPE },
    );
    flap.push(
      { offset: o(landing + STORY.fall * 0.5), scale: "1 1", opacity: 0 },
      { offset: o(landing + STORY.fall * 0.7), scale: "1 -1", opacity: 1 },
      { offset: 1, scale: "1 -1", opacity: 1 },
    );
    folds.push(
      { offset: o(landing + STORY.fall * 0.25), opacity: 1 },
      { offset: o(landing + STORY.fall * 0.25 + handover), opacity: 0 },
      { offset: 1, opacity: 0 },
    );
    pocket.push(
      { offset: o(landing + STORY.fall * 0.6), opacity: 0 },
      { offset: o(landing + STORY.fall * 0.8), opacity: 1 },
      { offset: 1, opacity: 1 },
    );
    pop.push(
      { offset: o(landing + STORY.fall * 0.5), scale: "1", opacity: 1 },
      { offset: 1, scale: "0.9", opacity: 0 },
    );
  } else {
    // The keel stays under the wing for the whole flight (upside down at
    // the top of a loop, as a real one is), and the plane turns upright as it
    // unfolds.
    const endAngle = unwrap(0, shown(rest.angle));
    move.push({ offset: 1, translate: px(finish.point) });
    turn.push(
      {
        offset: o(landing + STORY.unfold * 0.5),
        rotate: `${round(endAngle)}deg`,
      },
      { offset: 1, rotate: `${round(endAngle)}deg` },
    );
    shape.push(
      { offset: o(landing + handover), clipPath: PLANE },
      { offset: o(landing + STORY.unfold * 0.6), clipPath: ENVELOPE },
      { offset: 1, clipPath: ENVELOPE },
    );
    flap.push(
      { offset: o(landing + STORY.unfold * 0.45), scale: "1 1", opacity: 0 },
      { offset: o(landing + STORY.unfold * 0.7), scale: "1 1", opacity: 1 },
      { offset: o(unfolded), scale: "1 -1", opacity: 1 },
      { offset: 1, scale: "1 -1", opacity: 1 },
    );
    folds.push(
      { offset: o(landing), opacity: 1 },
      { offset: o(landing + handover), opacity: 0 },
      { offset: 1, opacity: 0 },
    );
    pocket.push(
      { offset: o(landing + STORY.unfold * 0.5), opacity: 0 },
      { offset: o(landing + STORY.unfold * 0.8), opacity: 1 },
      { offset: 1, opacity: 1 },
    );
    pop.push(
      { offset: o(unfolded + STORY.deliver * 0.6), scale: "1", opacity: 1 },
      { offset: 1, scale: "0.85", opacity: 0 },
    );
    letter.push(
      {
        offset: o(unfolded),
        translate: px(finish.point),
        scale: "0.8",
        opacity: 0,
      },
      {
        offset: o(unfolded + 60),
        translate: px(finish.point),
        scale: "0.8",
        opacity: 1,
      },
      {
        offset: o(unfolded + STORY.deliver * 0.75),
        translate: px(to),
        scale: "0.45",
        opacity: 1,
      },
      { offset: 1, translate: px(to), scale: "0.3", opacity: 0 },
    );
  }
  if (falls || home)
    letter.push({
      offset: 1,
      translate: px(start.point),
      scale: "0.8",
      opacity: 0,
    });
  mirror.push({ offset: 1, scale: mirror[mirror.length - 1].scale });
  return {
    length,
    takeoff,
    landing,
    move,
    turn,
    mirror,
    shape,
    pop,
    flap,
    folds,
    pocket,
    letter,
    dashes,
  };
}
/** Reduced motion: no flight. A closed envelope fades in beside the sender and
 * out again, then an open one beside the receiver; one that was not taken
 * (`alone`) only shows the sender's. Keyframes for the craft's two showings
 * (`first`, `second`). */
export function stillStory(alone: boolean): {
  first: Keyframe[];
  second: Keyframe[];
} {
  const show = (from: number, to: number): Keyframe[] => [
    { offset: 0, opacity: 0 },
    { offset: from, opacity: 0 },
    { offset: from + 0.08, opacity: 1 },
    { offset: to - 0.08, opacity: 1 },
    { offset: to, opacity: 0 },
    { offset: 1, opacity: 0 },
  ];
  return alone
    ? { first: show(0, 0.6), second: [{ opacity: 0 }, { opacity: 0 }] }
    : { first: show(0, 0.5), second: show(0.45, 0.95) };
}
