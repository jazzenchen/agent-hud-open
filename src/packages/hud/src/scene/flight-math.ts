// A flight's timing and how its keyframes write places and angles.
import type { Point } from "./flight-route.ts";

/** CSS ease-in-out (cubic-bezier(0.42, 0, 0.58, 1)) as a function of time. */
export function easeInOut(time: number): number {
  const curve = (s: number, p1: number, p2: number) =>
    3 * (1 - s) * (1 - s) * s * p1 + 3 * (1 - s) * s * s * p2 + s * s * s;
  let low = 0;
  let high = 1;
  for (let index = 0; index < 30; index++) {
    const s = (low + high) / 2;
    if (curve(s, 0.42, 0.58) < time) low = s;
    else high = s;
  }
  return curve((low + high) / 2, 0, 1);
}

/** The time at which ease-in-out has gone `progress` of the way. */
export function easeInOutInverse(progress: number): number {
  let low = 0;
  let high = 1;
  for (let index = 0; index < 30; index++) {
    const time = (low + high) / 2;
    if (easeInOut(time) < progress) low = time;
    else high = time;
  }
  return (low + high) / 2;
}

export const round = (value: number) => Math.round(value * 10) / 10;
export const fix = (value: number) => Math.round(value * 10000) / 10000;
export const px = (point: Point) => `${round(point.x)}px ${round(point.y)}px`;
/** An angle turned by whole turns to be nearest `near`, so a rotation never
 * takes the long way round. */
export const unwrap = (angle: number, near: number) =>
  angle + 360 * Math.round((near - angle) / 360);
