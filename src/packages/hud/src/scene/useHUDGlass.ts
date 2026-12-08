import { useEffect, useRef, useState } from "react";
import type { GlassShape, HUDGlassLayer } from "../PanelContext";

/** How long the panel has to stay put before the glass goes behind it: its
 * 0.4 s tween, and a little. */
const SETTLE_MS = 450;

/** The system's glass behind a piece of the HUD (the open panel, the dock,
 * one of its ends), once it has stopped moving. The glass cannot follow the
 * HUD's tweens, so it is taken away the moment the piece moves, resizes or
 * goes, and laid again where `measure` finds it once it has been still for a
 * moment. Answers whether it is there. */
export function useHUDGlass({
  name,
  lay,
  active,
  settleKey,
  measure,
  dark,
  clear,
  transparency,
}: {
  /** Which glass this is, one per piece. */
  name: string;
  lay?: HUDGlassLayer;
  /** The piece is shown and nothing (a drag, a peek, a fold) moves it. */
  active: boolean;
  /** Changes whenever the piece's place or size does. */
  settleKey: string;
  measure: () => GlassShape | null;
  dark: boolean;
  /** The clear glass rather than the frosted one (Clear glass). */
  clear: boolean;
  /** The piece's transparency: near its top the glass is drawn thinner. */
  transparency: number;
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
      void lay(name, null, dark, clear, transparency).catch(() => undefined);
    }
    if (!active) return;
    let stale = false;
    const timer = setTimeout(() => {
      const shape = measured.current();
      if (stale || !shape) return;
      laid.current = true;
      void lay(name, shape, dark, clear, transparency)
        .then((there) => {
          if (!stale && there) setGlassed(true);
        })
        .catch(() => undefined);
    }, SETTLE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [name, lay, active, settleKey, dark, clear, transparency]);
  useEffect(
    () => () => {
      if (laid.current && lay)
        void lay(name, null, false, false, 0).catch(() => undefined);
    },
    [name, lay],
  );
  return glassed;
}
