import { useEffect, useState } from "react";
import { HUD_METRICS } from "../model";

/**
 * A hardware notch's row stays dark whatever the appearance, at rest and
 * while a reminder shows its wings, so it stays one with the camera
 * housing: black. What opens out of the row takes the look itself (Open
 * HUDLook.inNotchRow). A closing panel keeps its own look while it shrinks and the row's takes over once it is
 * back in the row; at once, a light panel would turn into a black block.
 */
export function useInNotchRow({
  mode,
  hasNotch,
  open,
  peek,
  reduceMotion,
}: {
  mode: string;
  hasNotch: boolean;
  open: boolean;
  peek: boolean;
  reduceMotion: boolean;
}): boolean {
  const atNotchRow = mode === "notch" && hasNotch && !open && !peek;
  const settle = reduceMotion ? 0 : HUD_METRICS.duration;
  const [rowSettled, setRowSettled] = useState(atNotchRow);
  useEffect(() => {
    if (!atNotchRow) {
      setRowSettled(false);
      return;
    }
    if (settle === 0) {
      setRowSettled(true);
      return;
    }
    const timer = setTimeout(() => setRowSettled(true), settle * 1000);
    return () => clearTimeout(timer);
  }, [atNotchRow, settle]);
  return atNotchRow && rowSettled;
}
