import { useEffect, useRef, useState } from "react";
import type { GlassShape } from "../PanelContext";

/** How long the panel has to stay put before the glass goes behind it: its
 * 0.4 s tween, and a little. */
const SETTLE_MS = 450;

/** The system's glass behind the open panel, once it has stopped moving. The
 * glass cannot follow the panel's tweens, so it is taken away the moment the
 * panel moves, resizes or closes, and laid again where `measure` finds the
 * panel once it has been still for a moment. Answers whether it is there. */
export function useHUDGlass({
  lay,
  active,
  settleKey,
  measure,
  dark,
}: {
  lay?: (shape: GlassShape | null, dark: boolean) => Promise<boolean>;
  /** The panel is open and nothing else (a drag, a peek) moves it. */
  active: boolean;
  /** Changes whenever the panel's place or size does. */
  settleKey: string;
  measure: () => GlassShape | null;
  dark: boolean;
}): boolean {
  const [glassed, setGlassed] = useState(false);
  const laid = useRef(false);
  const measured = useRef(measure);
  measured.current = measure;
  useEffect(() => {
    if (!lay) return;
    setGlassed(false);
    if (laid.current) {
      laid.current = false;
      void lay(null, dark).catch(() => undefined);
    }
    if (!active) return;
    let stale = false;
    const timer = setTimeout(() => {
      const shape = measured.current();
      if (stale || !shape) return;
      laid.current = true;
      void lay(shape, dark)
        .then((there) => {
          if (!stale && there) setGlassed(true);
        })
        .catch(() => undefined);
    }, SETTLE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [lay, active, settleKey, dark]);
  useEffect(
    () => () => {
      if (laid.current && lay) void lay(null, false).catch(() => undefined);
    },
    [lay],
  );
  return glassed;
}
