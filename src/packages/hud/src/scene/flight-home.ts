// The end of a flight whose message was not taken: the plane turns round,
// flies to the bubble of messages that wait for the person, and goes into it.
import { easeInOut, px, round, unwrap } from "./flight-math.ts";
import type { Story } from "./flight-plan.ts";
import { measure, type Cubic, type Point } from "./flight-route.ts";
import { PLANE } from "./flight-shapes.ts";
import { STORY } from "./flight-steps.ts";

/** Where it ends: in the bubble (`into`), at once where its first route led
 * there, else by `route`, once it turned round. */
export interface Home {
  into: Point;
  route?: readonly Cubic[];
}

/** The craft drawn mirrored, or not. */
export const flipped = (mirrored: boolean) => (mirrored ? "-1 1" : "1 1");

/** Adds the end to the story's parts. `o` writes a time as an offset, and
 * the plane lands heading where `heading` draws it, `mirrored` or not. */
export function flyHome(
  parts: Pick<
    Story,
    "move" | "turn" | "mirror" | "shape" | "flap" | "folds" | "pocket" | "pop"
  >,
  home: Home,
  time: {
    o: (time: number) => number;
    turned: number;
    arrived: number;
    samples: number;
  },
  { heading, mirrored }: { heading: number; mirrored: boolean },
): void {
  const { move, turn, mirror, shape, flap, folds, pocket, pop } = parts;
  const { o, turned, arrived, samples } = time;
  if (home.route) {
    // It turns round where it is, its drawing flipping over as a plane's
    // would seen from the side, so it never flies home tail first or
    // upside down: the heading is half round and so is the drawing.
    const back = measure(home.route);
    const drawn = (angle: number) => angle - (mirrored ? 0 : 180);
    mirror.push({ offset: o(turned), scale: flipped(!mirrored) });
    const first = back.at(0);
    heading = unwrap(drawn(first.angle), heading);
    move.push({ offset: o(turned), translate: px(first.point) });
    turn.push({ offset: o(turned), rotate: `${round(heading)}deg` });
    for (let index = 1; index <= samples; index++) {
      const share = index / samples;
      const { point, angle } = back.at(easeInOut(share));
      heading = unwrap(drawn(angle), heading);
      const offset = o(turned + STORY.home * share);
      move.push({ offset, translate: px(point) });
      turn.push({ offset, rotate: `${round(heading)}deg` });
    }
  }
  // Into the bubble, still a plane: it is the bubble's icon.
  move.push({ offset: 1, translate: px(home.into) });
  turn.push({ offset: 1, rotate: `${round(heading)}deg` });
  shape.push({ offset: 1, clipPath: PLANE });
  flap.push({ offset: 1, scale: "1 1", opacity: 0 });
  folds.push({ offset: 1, opacity: 1 });
  pocket.push({ offset: 1, opacity: 0 });
  pop.push(
    { offset: o(arrived), scale: "1", opacity: 1 },
    { offset: o(arrived + STORY.tuck * 0.7), scale: "0.6", opacity: 1 },
    { offset: 1, scale: "0.4", opacity: 0 },
  );
}
