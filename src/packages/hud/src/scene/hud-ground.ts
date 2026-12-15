import type { SurfaceAppearance, SurfaceClearGlass } from "@agent-hud/protocol";
import type { HUDConfig } from "../model";

/** Resolve a surface's light/dark polarity, honoring explicit `dark`/`light`
 * independently of the app or sibling surface. */
export function resolveSurfaceAppearance(
  surfaceAppearance: SurfaceAppearance | undefined,
  appAppearance: "dark" | "light" | "system",
  systemLight: boolean,
): { light: boolean; explicit: boolean } {
  if (surfaceAppearance === "light") return { light: true, explicit: true };
  if (surfaceAppearance === "dark") return { light: false, explicit: true };
  const light =
    appAppearance === "light" || (appAppearance === "system" && systemLight);
  return { light, explicit: false };
}

/** Resolve whether a surface uses system glass, falling back to app setting. */
export function resolveSurfaceGlass(
  surfaceClearGlass: SurfaceClearGlass | undefined,
  appClearGlass: boolean,
): boolean {
  if (typeof surfaceClearGlass === "boolean") return surfaceClearGlass;
  return appClearGlass;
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
  config: Pick<HUDConfig, "mode" | "dockTransparency" | "solidTransparency"> &
    Partial<Pick<HUDConfig, "hudSurface" | "panelSurface">> &
    GlassChoice,
  light: boolean,
) {
  const clearGlass = resolveSurfaceGlass(
    config.mode === "simple" ? config.hudSurface?.clearGlass : undefined,
    Boolean(config.clearGlass),
  );
  return hudGround(
    light,
    1 - dockTransparency(config),
    darkensWithSee({ ...config, clearGlass }),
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
  '-apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif';

/** How the panel and its Simple dock read, light or dark, and the panel's
 * ground. The panel and the Simple dock resolve their `appearance`,
 * `transparency` and `clearGlass` independently on the same screen. */
export function hudLook(config: HUDConfig, systemLight: boolean) {
  const panelSee = panelTransparency(config);
  const panelGlass = resolveSurfaceGlass(
    config.panelSurface?.clearGlass,
    config.clearGlass,
  );
  const panelApp = resolveSurfaceAppearance(
    config.panelSurface?.appearance,
    config.appearance,
    systemLight,
  );
  // Light chosen for the panel alone still takes the dark ink once its
  // ground has darkened with the desktop it lets through, as the app's does.
  const light = readsLight(panelApp.light, {
    clearGlass: panelGlass,
    glassStyle: config.glassStyle,
    solidTransparency: panelSee,
  });

  const dockSee = dockTransparency(config);
  const dockGlass = resolveSurfaceGlass(
    config.mode === "simple" ? config.hudSurface?.clearGlass : undefined,
    config.clearGlass,
  );
  const dockApp = resolveSurfaceAppearance(
    config.mode === "simple" ? config.hudSurface?.appearance : undefined,
    config.appearance,
    systemLight,
  );
  // A Notch out of the notch keeps the notch's black, off glass.
  const dockLight =
    !(config.notchDocked && dockSee === 0) &&
    readsLight(dockApp.light, {
      clearGlass: dockGlass,
      glassStyle: config.glassStyle,
      solidTransparency: dockSee,
    });

  const see = 1 - panelSee;
  return {
    light,
    dockLight,
    ...hudGround(
      light,
      see,
      darkensWithSee({ clearGlass: panelGlass, glassStyle: config.glassStyle }),
    ),
  };
}

/** The transparencies a screen's HUD draws with: as chosen, over the
 * slider's whole range (at 100 % the glass alone, with no colour over it),
 * and none at all where macOS is set to Reduce Transparency. */
export function glassLook<
  T extends Pick<
    HUDConfig,
    "clearGlass" | "solidTransparency" | "dockTransparency"
  > &
    Partial<Pick<HUDConfig, "hudSurface" | "panelSurface">>,
>(config: T, reducesTransparency: boolean): T {
  if (!reducesTransparency) return config;
  const panelGlass = resolveSurfaceGlass(
    config.panelSurface?.clearGlass,
    config.clearGlass,
  );
  const dockGlass = resolveSurfaceGlass(
    config.hudSurface?.clearGlass,
    config.clearGlass,
  );
  if (!panelGlass && !dockGlass) return config;
  return {
    ...config,
    ...(panelGlass
      ? {
          solidTransparency: 0,
          panelSurface: config.panelSurface
            ? { ...config.panelSurface, transparency: 0 }
            : undefined,
        }
      : {}),
    ...(dockGlass
      ? {
          dockTransparency: 0,
          hudSurface: config.hudSurface
            ? { ...config.hudSurface, transparency: 0 }
            : undefined,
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
