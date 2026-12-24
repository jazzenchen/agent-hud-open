import { createContext, useContext, useMemo, type ReactNode } from "react";
import { statusColor } from "./model";
import {
  lookGround,
  markLevelText,
  type Ground,
  type MarkLevel,
} from "./tokens";

const LookGround = createContext(false);
const ColourBlind = createContext(false);

/** The app's own setting, for the one place that draws a HUD from the app's
 * snapshot: every ground below it takes its levels' colours from here. */
export function HUDColourBlindProvider({
  colorblind,
  children,
}: {
  colorblind: boolean;
  children: ReactNode;
}) {
  return (
    <ColourBlind.Provider value={colorblind}>{children}</ColourBlind.Provider>
  );
}

/** Tells what the HUD draws inside whether it lies on a ground the desktop
 * shows through (Open's `hudLook` in the environment): a solid surface with
 * a transparency. Set once where a screen's look is drawn, the HUD itself and
 * every picture of it. The colours that tell levels apart come from the
 * nearest HUDColourBlindProvider above, so a ground drawn inside another one
 * keeps the app's choice without being told again. */
export function HUDGroundProvider({
  look,
  children,
}: {
  look: { solidTransparency: number };
  children: ReactNode;
}) {
  const { seeThrough = false } = lookGround(look, false);
  const colorblind = useContext(ColourBlind);
  return (
    <LookGround.Provider value={seeThrough}>
      <ColourBlind.Provider value={colorblind}>{children}</ColourBlind.Provider>
    </LookGround.Provider>
  );
}

/** The ground a piece of the HUD drawn `light` or dark stands on: its own
 * appearance, which can differ from the look's (the notch row stays dark),
 * on the look's see-through or opaque ground. */
export function useGround(light: boolean): Ground {
  const seeThrough = useContext(LookGround);
  const colorblind = useContext(ColourBlind);
  return useMemo(
    () => ({ light, seeThrough, colorblind }),
    [light, seeThrough, colorblind],
  );
}

/** A mark's level as text on the ground of a piece drawn `light` or dark: the
 * mark's own colour on an opaque ground, as before, and the level's
 * see-through text shade (the idle grey's for none) where the desktop shows
 * through, where the bright fills fall to about 1.5:1 on a mid-grey ground. */
export function useMarkLevelText(light: boolean): (level: MarkLevel) => string {
  const ground = useGround(light);
  return useMemo(
    () =>
      ground.seeThrough
        ? (level: MarkLevel) => markLevelText(level, ground)
        : statusColor,
    [ground],
  );
}
