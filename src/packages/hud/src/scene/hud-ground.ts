import type { HUDConfig } from "../model";

/** Where a light look lets the desktop through, the transparency past which
 * the HUD takes the dark look's ink, in one step: a fade would pass through
 * grey ink on a grey ground. Its ground has darkened smoothly towards the
 * dark look's on the way (`hudGround`'s `darkens`). Statistics does the same
 * (global.css). */
export const LIGHT_INK_TURNS_AT = 0.62;

type GlassChoice = Partial<Pick<HUDConfig, "clearGlass" | "glassStyle">>;

/** Whether a light ground darkens as it lets the desktop through: always,
 * except over regular glass, which carries light and dark itself. */
export function darkensWithSee(config: GlassChoice): boolean {
  return !(config.clearGlass && config.glassStyle === "regular");
}

/** Whether the HUD reads light: a light appearance, unless its look lets so
 * much of the desktop through that it has turned to the dark look. */
export function readsLight(
  light: boolean,
  config: GlassChoice & Pick<HUDConfig, "solidTransparency">,
): boolean {
  return (
    light &&
    (!darkensWithSee(config) || config.solidTransparency <= LIGHT_INK_TURNS_AT)
  );
}

/** The HUD's ground: its fill, and the outline and shadow that belong to it.
 * Transparency runs it from opaque (`alpha` 1) to fully clear, the outline
 * and shadow fading with it; logos, bots and text are drawn over it at full
 * strength. A light ground that `darkens` also runs from its own grey
 * towards the dark look's black as it clears. */
export function hudGround(light: boolean, alpha: number, darkens = false) {
  const level = (base: number) => Math.round(darkens ? base * alpha : base);
  return {
    fill: light
      ? `rgba(${level(245)},${level(245)},${level(247)},${alpha})`
      : `rgba(0,0,0,${alpha})`,
    outline: light
      ? `rgba(0,0,0,${0.106 * alpha})`
      : `rgba(255,255,255,${0.075 * alpha})`,
    shadow: `0 9px 30px rgba(0,0,0,${0.133 * alpha})`,
  };
}

/** The ground of a Simple dock (its row of marks, its ends): its own
 * transparency. Elsewhere, the look's. */
export function dockTransparency(
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency">,
) {
  return config.mode === "simple"
    ? config.dockTransparency
    : config.solidTransparency;
}

export function dockGround(
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency"> &
    GlassChoice,
  light: boolean,
) {
  return hudGround(light, 1 - dockTransparency(config), darkensWithSee(config));
}

/** A piece's fill where glass can go behind it: solid until it does, then
 * the transparency's own; without glass, the transparency's own throughout. */
export function glassFill(
  light: boolean,
  transparency: number,
  glass: boolean,
  glassed: boolean,
  darkens = false,
) {
  return hudGround(light, glass && !glassed ? 1 : 1 - transparency, darkens)
    .fill;
}

/** The HUD's type: the system's text face. */
export const HUD_FONT =
  '-apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif';

/** How the HUD and its dock read, light or dark, and the HUD's ground. A
 * Simple dock has a transparency of its own, and its ink turns by that. */
export function hudLook(config: HUDConfig, systemLight: boolean) {
  const lightLook =
    config.appearance === "light" ||
    (config.appearance === "system" && systemLight);
  const light = readsLight(lightLook, config);
  // A Notch out of the notch keeps the notch's black, off glass.
  const dockLight =
    !(config.notchDocked && dockTransparency(config) === 0) &&
    readsLight(lightLook, {
      ...config,
      solidTransparency: dockTransparency(config),
    });
  const see = 1 - config.solidTransparency;
  return { light, dockLight, ...hudGround(light, see, darkensWithSee(config)) };
}

/** The transparencies a screen's HUD draws with: as chosen, over the
 * slider's whole range (at 100 % the glass alone, with no colour over it),
 * and none at all where macOS is set to Reduce Transparency, which draws the
 * HUD solid, glass and all, as macOS draws its own. */
export function glassLook<
  T extends Pick<
    HUDConfig,
    "clearGlass" | "solidTransparency" | "dockTransparency"
  >,
>(config: T, reducesTransparency: boolean): T {
  if (!config.clearGlass || !reducesTransparency) return config;
  return { ...config, solidTransparency: 0, dockTransparency: 0 };
}

/** The transparency the system's own Liquid Glass stands for, with Liquid
 * Glass set to Match system: `tint` runs from 0 (the system's clearest, the
 * clear glass alone) to 1 (fully tinted), which draws the clear glass under
 * `SYSTEM_TINTED` of the look's colour, plainly tinted and still glass. */
export const SYSTEM_TINTED = 0.7;

export function glassTransparencyFromTint(tint: number): number {
  return 1 - SYSTEM_TINTED * Math.min(1, Math.max(0, tint));
}
