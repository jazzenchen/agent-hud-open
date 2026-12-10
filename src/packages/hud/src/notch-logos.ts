// The logos a Notch shows when its "Show logos" switch is on: in the notch,
// split between the two sides of the camera, which the notch grows sideways
// to hold; out of the notch they are its pill's (geometry.ts `bare`).
import type { HUDRect } from "./geometry.ts";
import type { HUDConfig } from "./model.ts";

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

export interface NotchLogoWings {
  logo: number;
  gap: number;
  pad: number;
  /** How many logos each side holds: the first half on the left. */
  left: number;
  right: number;
  leftWidth: number;
  rightWidth: number;
}

/** The two sides' room for `count` logos on a notch `height` points tall, by
 * the shared Size and Logo spacing; none with the switch off. */
export function notchLogoWings(
  config: Pick<
    HUDConfig,
    "mode" | "notchLogos" | "simpleSize" | "simpleGapScale"
  >,
  count: number,
  height: number,
): NotchLogoWings | null {
  if (config.mode !== "notch" || !config.notchLogos || count < 1) return null;
  const size = clamp(config.simpleSize, 12, 60);
  const logo = Math.min(Math.round(size * 0.68), Math.max(10, height - 8));
  const gap = Math.round(size * clamp(config.simpleGapScale, 0.1, 0.6) * 0.7);
  const pad = Math.max(6, Math.round(logo * 0.5));
  const left = Math.ceil(count / 2);
  const right = count - left;
  const run = (k: number) => (k ? pad * 2 + k * logo + (k - 1) * gap : 0);
  return {
    logo,
    gap,
    pad,
    left,
    right,
    leftWidth: run(left),
    rightWidth: run(right),
  };
}

/** The notch's frame grown sideways for its logos. */
export function widenNotch(
  frame: HUDRect,
  wings: NotchLogoWings | null,
): HUDRect {
  if (!wings) return frame;
  return {
    ...frame,
    x: frame.x - wings.leftWidth,
    width: frame.width + wings.leftWidth + wings.rightWidth,
  };
}

/** Where each logo sits in the grown notch, from its left edge. */
export function notchLogoPlaces(
  wings: NotchLogoWings,
  width: number,
): number[] {
  const step = wings.logo + wings.gap;
  return [
    ...Array.from({ length: wings.left }, (_, i) => wings.pad + i * step),
    ...Array.from(
      { length: wings.right },
      (_, i) => width - wings.rightWidth + wings.pad + i * step,
    ),
  ];
}
