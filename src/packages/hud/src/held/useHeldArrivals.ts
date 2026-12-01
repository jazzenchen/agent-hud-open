import { useCallback, useLayoutEffect, useRef, useState } from "react";
import {
  FLIGHT_FRESHNESS_MS,
  type HUDFlightCommand,
} from "../scene/flight-queue";

/** A message shows by itself after this long, should its plane still wait
 * its turn, or its animation never end. */
const ARRIVES_WITHIN_MS = 12_000;

/** The messages whose plane has not reached the bubble yet, so the bubble
 * counts each as it lands. None where flights are hidden (`off`). */
export function useHeldArrivals(
  flights: readonly HUDFlightCommand[] | undefined,
  off: boolean,
) {
  const seen = useRef(0);
  const [arriving, setArriving] = useState<ReadonlySet<string>>(new Set());
  const land = useCallback((ids: readonly string[]) => {
    setArriving((now) =>
      ids.some((id) => now.has(id))
        ? new Set([...now].filter((id) => !ids.includes(id)))
        : now,
    );
  }, []);
  // Before the first paint, or the message would show for a frame.
  useLayoutEffect(() => {
    const coming: string[] = [];
    for (const { flight, sequence, at } of flights ?? []) {
      if (sequence <= seen.current) continue;
      seen.current = sequence;
      if (flight.held && performance.now() - at < FLIGHT_FRESHNESS_MS)
        coming.push(flight.held);
    }
    if (off || !coming.length) return;
    setArriving((now) => new Set([...now, ...coming]));
    setTimeout(() => land(coming), ARRIVES_WITHIN_MS);
  }, [flights]);
  return { arriving, land };
}
