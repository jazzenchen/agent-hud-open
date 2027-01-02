/* What a Simple mark draws round and beside its logo: rings, a segmented
 * ring or bars. The HUD strip and Settings' preview both draw marks with
 * these. */
import type { CSSProperties } from "react";
import { markTrack, type RingItem } from "./mark-windows";
import { UsageBars } from "./UsageBars";
import { UsageRing } from "./UsageRing";
import { simpleRingSpec, simpleSegmentSpec, type RingStyle } from "./arcs";

export {
  markTrack,
  markWindows,
  markItems,
  type RingItem,
} from "./mark-windows";

/** A Simple mark's ring, filling the mark round its logo. A mark with no
 * window to draw, such as one billed by balance alone, keeps an empty track,
 * so its logo sits in the same ring as its neighbours'. */
export function MarkRing({
  style,
  items,
  showDots = false,
  size,
  ringWidth,
  light,
  reduceMotion,
  styles = { position: "absolute", inset: 0 },
}: {
  style: RingStyle;
  items: RingItem[];
  showDots?: boolean;
  size: number;
  ringWidth: number;
  light: boolean;
  reduceMotion?: boolean;
  /** Where it sits in the mark: over the whole of it unless told. */
  styles?: CSSProperties;
}) {
  return (
    <UsageRing
      style={style}
      items={
        items.length ? items : [{ percent: null, color: markTrack(light) }]
      }
      spec={
        showDots && style === "segments" && items.length > 1
          ? simpleSegmentSpec(size, ringWidth)
          : simpleRingSpec(size, ringWidth)
      }
      track={markTrack(light)}
      reduceMotion={reduceMotion}
      styles={styles}
    />
  );
}

/** A Simple mark's bars beside its logo: 1.09 marks long, half a point thicker
 * than its ring would be, 1.5 pt apart at 22 pt. */
export function MarkBars({
  items,
  length,
  height,
  size,
  ringWidth,
  light,
  reduceMotion,
}: {
  items: RingItem[];
  length: number;
  height: number;
  size: number;
  ringWidth: number;
  light: boolean;
  reduceMotion?: boolean;
}) {
  return (
    <UsageBars
      items={items}
      length={length}
      height={height}
      thickness={ringWidth + 0.5}
      gap={Math.max(1, size * 0.068)}
      track={markTrack(light)}
      reduceMotion={reduceMotion}
    />
  );
}
