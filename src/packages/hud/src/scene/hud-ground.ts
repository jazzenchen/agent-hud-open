import type { HUDSurface } from "@agent-hud/protocol";
import type { HUDConfig } from "../model";

const HEX_COLOR = /^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;

export function isHexColor(value: unknown): value is string {
  return typeof value === "string" && HEX_COLOR.test(value);
}

function channels(hex: string): [number, number, number, number] {
  const raw = hex.slice(1);
  const pair = (at: number, short: boolean) =>
    parseInt(short ? raw[at] + raw[at] : raw.slice(at * 2, at * 2 + 2), 16);
  const short = raw.length <= 4;
  const alpha = raw.length === 4 || raw.length === 8 ? pair(3, short) / 255 : 1;
  return [pair(0, short), pair(1, short), pair(2, short), alpha];
}

/** Expand #rgb/#rgba/#rrggbb/#rrggbbaa with an optional opacity multiplier. */
export function colorWithOpacity(hex: string, opacity?: number): string {
  const [r, g, b, a] = channels(hex);
  const alpha =
    opacity === undefined
      ? a
      : Math.max(0, Math.min(1, a * Math.max(0, Math.min(1, opacity))));
  return `rgba(${r},${g},${b},${Number(alpha.toFixed(3))})`;
}

/** A surface's own colour, where its style is a colour of its own. */
export function surfaceColor(surface: HUDSurface | undefined): string | null {
  return surface?.appearance === "custom" && isHexColor(surface.backgroundColor)
    ? surface.backgroundColor
    : null;
}

/** Whether a surface's style is light: as chosen, the system's where it
 * follows the system (or is unset), and for a colour of its own whether the
 * colour is light, so its text is dark. */
export function surfaceLight(
  surface: HUDSurface | undefined,
  systemLight: boolean,
): boolean {
  if (surface?.appearance === "light") return true;
  if (surface?.appearance === "dark") return false;
  const color = surfaceColor(surface);
  if (!color) return systemLight;
  const [r, g, b] = channels(color).map((c) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4;
}

/** Whether glass goes behind a surface, and which: "system" is clear glass
 * whose transparency follows System Settings (`getScreenHUDConfig`). */
export function surfaceGlass(surface: HUDSurface | undefined): {
  on: boolean;
  style: "regular" | "clear";
} {
  const glass = surface?.glass ?? "off";
  return {
    on: glass !== "off",
    style: glass === "regular" ? "regular" : "clear",
  };
}

/** The surface a screen's resting HUD draws on: a Floating dock's (a notch
 * dragged out included) its own, the notch row the panel's. */
export function dockSurface(
  config: Pick<HUDConfig, "mode" | "hudSurface" | "panelSurface">,
): HUDSurface | undefined {
  return config.mode === "simple" ? config.hudSurface : config.panelSurface;
}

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

/** The HUD's ground: its fill, and the outline and shadow that belong to it. */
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

/** The panel's own transparency (0 solid to 1 clear), preferring `panelSurface`
 * over legacy `solidTransparency`. */
export function panelTransparency(
  config: Pick<HUDConfig, "solidTransparency"> &
    Partial<Pick<HUDConfig, "panelSurface">>,
): number {
  const t = config.panelSurface?.transparency;
  return typeof t === "number" ? t : config.solidTransparency;
}

/** The ground of a Simple dock (its row of marks, its ends): its own
 * `hudSurface.transparency` (or legacy `dockTransparency`). Elsewhere, the panel's. */
export function dockTransparency(
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency"> &
    Partial<Pick<HUDConfig, "hudSurface" | "panelSurface">>,
) {
  if (config.mode === "simple") {
    const t = config.hudSurface?.transparency;
    return typeof t === "number" ? t : config.dockTransparency;
  }
  return panelTransparency(config);
}

export function dockGround(
  config: Pick<
    HUDConfig,
    | "mode"
    | "dockTransparency"
    | "solidTransparency"
    | "hudSurface"
    | "panelSurface"
  >,
  light: boolean,
) {
  const glass = surfaceGlass(dockSurface(config));
  return hudGround(
    light,
    1 - dockTransparency(config),
    darkensWithSee({ clearGlass: glass.on, glassStyle: glass.style }),
  );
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
  '-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif';

/** The HUD's fixed-width face for commands, selectors, and code previews. */
export const HUD_MONO_FONT =
  'ui-monospace, "SF Mono", "Cascadia Mono", "Cascadia Code", Consolas, monospace';

/** How the panel and the resting HUD read, light or dark, and the panel's
 * ground. Each takes its own surface's style, glass and transparency; the
 * notch row at the hardware notch reads dark. */
export function hudLook(config: HUDConfig, systemLight: boolean) {
  const panelSee = panelTransparency(config);
  const panelGlass = surfaceGlass(config.panelSurface);
  // A light style still takes the dark ink once its ground has darkened
  // with the desktop it lets through.
  const light = readsLight(surfaceLight(config.panelSurface, systemLight), {
    clearGlass: panelGlass.on,
    glassStyle: panelGlass.style,
    solidTransparency: panelSee,
  });
  const dockSee = dockTransparency(config);
  const dockGlass = surfaceGlass(dockSurface(config));
  // The notch row at the notch is black, so what it holds reads dark.
  const dockLight =
    config.mode === "simple" &&
    readsLight(surfaceLight(config.hudSurface, systemLight), {
      clearGlass: dockGlass.on,
      glassStyle: dockGlass.style,
      solidTransparency: dockSee,
    });
  return {
    light,
    dockLight,
    ...hudGround(
      light,
      1 - panelSee,
      darkensWithSee({
        clearGlass: panelGlass.on,
        glassStyle: panelGlass.style,
      }),
    ),
  };
}

/** The transparencies a screen's HUD draws with: as chosen, over the
 * slider's whole range (at 100 % the glass alone, with no colour over it),
 * and none at all where macOS is set to Reduce Transparency. */
export function glassLook<
  T extends Pick<
    HUDConfig,
    | "mode"
    | "solidTransparency"
    | "dockTransparency"
    | "hudSurface"
    | "panelSurface"
  >,
>(config: T, reducesTransparency: boolean): T {
  if (!reducesTransparency) return config;
  const panelGlass = surfaceGlass(config.panelSurface).on;
  const dockGlass = surfaceGlass(config.hudSurface).on;
  if (!panelGlass && !dockGlass) return config;
  return {
    ...config,
    ...(panelGlass
      ? {
          solidTransparency: 0,
          panelSurface: { ...config.panelSurface, transparency: 0 },
        }
      : {}),
    ...(dockGlass
      ? {
          dockTransparency: 0,
          hudSurface: { ...config.hudSurface, transparency: 0 },
        }
      : {}),
  };
}

/** The transparency the system's own Liquid Glass stands for, with Liquid
 * Glass set to Match system. */
export const SYSTEM_TINTED = 0.7;

export function glassTransparencyFromTint(tint: number): number {
  return 1 - SYSTEM_TINTED * Math.min(1, Math.max(0, tint));
}
