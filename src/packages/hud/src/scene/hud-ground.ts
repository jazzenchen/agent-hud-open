import type { HUDConfig } from "../model";

/** Where a light look lets the desktop through, the transparency past which
 * the HUD takes the dark look's ink, in one step: a fade would pass through
 * grey ink on a grey ground. Its ground has darkened smoothly towards the
 * dark look's on the way (`hudGround`'s `darkens`). Statistics does the same
 * (global.css). */
export const LIGHT_INK_TURNS_AT = 0.62;

type GlassChoice = Partial<Pick<HUDConfig, "clearGlass" | "glassStyle">>;

/** The glass behind the open panel, its cards and the app's windows, which
 * carry text: always the regular glass, which frosts what it covers, as the
 * system's own menus, popovers and widgets are. The clear glass, which shows
 * what is behind it nearly as it is, Apple keeps for small controls over
 * media; the person's choice of it goes to the dock and its ends alone. */
export const PANEL_GLASS_STYLE: HUDConfig["glassStyle"] = "regular";

/** Whether a light ground darkens as it lets the desktop through: always,
 * except over regular glass, which carries light and dark itself. A style
 * not chosen is the regular one. */
export function darkensWithSee(config: GlassChoice): boolean {
  return !(config.clearGlass && config.glassStyle !== "clear");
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
  const dockLight = readsLight(lightLook, {
    ...config,
    solidTransparency: dockTransparency(config),
  });
  const see = 1 - config.solidTransparency;
  return { light, dockLight, ...hudGround(light, see, darkensWithSee(config)) };
}

/** What the transparency slider spans with Liquid Glass on, as drawn: the
 * slider's 0 % draws 0.3 (the Swift app's standard glass, "plainly dark or
 * light and plainly glass"), its 100 % draws 0.6 (that app's top, past which
 * the HUD's ink reads on bare desktop alone and regular glass turns light or
 * dark by itself, piece by piece). So the slider runs as the system's own
 * Liquid Glass slider does, from fully tinted to clearest, and the glass is
 * glass at every step. */
export const GLASS_TRANSPARENCY = { least: 0.3, most: 0.6 } as const;

/** The transparency drawn over Liquid Glass for the slider at `chosen`. */
export function glassTransparency(chosen: number): number {
  const t = Math.min(1, Math.max(0, chosen));
  return (
    GLASS_TRANSPARENCY.least +
    (GLASS_TRANSPARENCY.most - GLASS_TRANSPARENCY.least) * t
  );
}

/** The transparencies a screen's HUD draws with: with Liquid Glass on, the
 * slider's place within `GLASS_TRANSPARENCY`, and none at all where macOS is
 * set to Reduce Transparency, which draws the HUD solid, glass and all, as
 * macOS draws its own. Without Liquid Glass, as chosen. */
export function glassLook<
  T extends Pick<
    HUDConfig,
    "clearGlass" | "solidTransparency" | "dockTransparency"
  >,
>(config: T, reducesTransparency: boolean): T {
  if (!config.clearGlass) return config;
  const drawn = (chosen: number) =>
    reducesTransparency ? 0 : glassTransparency(chosen);
  return {
    ...config,
    solidTransparency: drawn(config.solidTransparency),
    dockTransparency: drawn(config.dockTransparency),
  };
}

/** Where the transparency slider starts with Liquid Glass on, for a screen
 * whose person has not moved it: where the system's own Liquid Glass slider
 * is (`tint`, 0 clearest to 1 fully tinted), as see-through as the glass the
 * person chose for the whole system. */
export function glassTransparencyFromTint(tint: number): number {
  return 1 - Math.min(1, Math.max(0, tint));
}
