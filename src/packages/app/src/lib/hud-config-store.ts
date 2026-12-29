// Display preferences as they are kept: global settings, each screen's own,
// and its panel layout. Reads, migrates and updates them, and works out one
// screen's HUD configuration from them.
import type {
  HUDSurface,
  PanelLayout,
  PanelSurface,
  SourcePreferences,
} from "@agent-hud/protocol";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import screenFields from "@agent-hud/protocol/hud-screen-fields.json" with { type: "json" };
import { usageStyle } from "@agent-hud/hud/usage-meter/arcs";
import { glassTransparencyFromTint } from "@agent-hud/hud/hud-ground";
import type { NativeHUDMonitor } from "./use-hud-geometry";

export interface HUDScreenContext {
  id: string;
  monitorIndex: number;
  notch: NativeHUDMonitor["notch"];
  floatingDrag?: boolean;
}

export function hudScreenContext(monitor: NativeHUDMonitor): HUDScreenContext {
  return {
    id: monitor.screenId,
    monitorIndex: monitor.index,
    notch: monitor.notch,
    floatingDrag: monitor.floatingDrag,
  };
}
type HardwareField = "monitorIndex" | "hasNotch" | "notchWidth" | "notchHeight";
// IslandPane's behavior and Bot logos use global Settings bindings. Expanded-panel
// switches and order belong to the selected screen's layout (PanelLayoutStore).
const globalKeys = [
  "botLogos",
  "hoverDelayMs",
  "collapseDelayMs",
  "messageFadeSeconds",
  "browserIntegration",
  "clipboardBubble",
  "clipboardFadeSeconds",
  "clipboardShortcut",
  "requiresOptionToOpen",
  "openImmediatelyAtTop",
  "animations",
  // The glass switch, on trial under Settings → Experimental: one for every
  // screen while glass is tried through.
  "clearGlass",
  "glassStyle",
  "glassFollowsSystem",
  "windowTransparency",
] as const satisfies readonly (keyof HUDConfig)[];
const oldSharedPanelKeys = [
  "sessionList",
  "quotaDetails",
  "resetCountdown",
  "tokenUsage",
  "panelWidth",
] as const satisfies readonly (keyof HUDConfig)[];
type GlobalField = (typeof globalKeys)[number];
export type HUDGlobalSettings = Partial<Pick<HUDConfig, GlobalField>>;
export type HUDScreenSettings = Partial<
  Omit<HUDConfig, HardwareField | GlobalField>
>;
/** Settings patch sent to `update`; nested surfaces may clear keys with `null`
 * or clear the whole override with `null`. */
export type HUDConfigPatch = Partial<
  Omit<HUDConfig, "hudSurface" | "panelSurface">
> & {
  hudSurface?: { [K in keyof HUDSurface]?: HUDSurface[K] | null } | null;
  panelSurface?: { [K in keyof PanelSurface]?: PanelSurface[K] | null } | null;
  resetHudOverrides?: boolean;
};
export interface HUDConfigStore {
  version: 3;
  global: HUDGlobalSettings;
  screens: Record<string, HUDScreenSettings>;
  screenDefaults?: HUDScreenSettings;
  sharedLayout?: PanelLayout;
  layouts?: Record<string, PanelLayout>;
  sharedPanelSurface?: PanelSurface;
  panelSurfaces?: Record<string, PanelSurface>;
  sources?: Record<string, SourcePreferences>;
  appDraft?: Record<string, unknown> | null;
}
const retainedOnReset = new Set([
  ...screenFields.physical,
  ...screenFields.presence,
]);
export function hasHUDStyleOverrides(
  settings: HUDScreenSettings | undefined,
  hasNotch: boolean,
): boolean {
  return Object.keys(settings ?? {}).some(
    (key) =>
      !retainedOnReset.has(key) &&
      (hasNotch || (key !== "notchLogos" && key !== "mergesBubbles")),
  );
}
const hardwareFields = new Set<string>([
  "monitorIndex",
  "hasNotch",
  "notchWidth",
  "notchHeight",
]);
const settingKeys = Object.keys(defaultHUDConfig).filter(
  (key) =>
    !hardwareFields.has(key) && !globalKeys.some((global) => global === key),
) as (keyof HUDScreenSettings)[];
function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function stringList(value: unknown): string[] | null {
  return Array.isArray(value)
    ? [
        ...new Set(
          value.filter(
            (item): item is string =>
              typeof item === "string" && item.length > 0,
          ),
        ),
      ]
    : null;
}
/** One projection for persisted documents, migration and updates; no runtime hardware is saved. */
function pickSettings<K extends keyof HUDConfig>(
  value: unknown,
  keys: readonly K[],
): Partial<Pick<HUDConfig, K>> {
  if (!record(value)) return {};
  return Object.fromEntries(
    keys.flatMap((key) => {
      let setting = value[key];
      const fallback = defaultHUDConfig[key];
      if (Array.isArray(fallback)) {
        const values = stringList(setting);
        if (!values) return [];
        // Unknown sections are omitted; unlisted sections retain the source's default order.
        setting =
          key === "panelSections"
            ? [
                ...values.filter((item) =>
                  (fallback as string[]).includes(item),
                ),
                ...fallback.filter((item) => !values.includes(item)),
              ]
            : values;
      } else if (record(fallback)) {
        if (!record(setting)) return [];
        setting = { ...setting };
      } else if (
        typeof setting !== typeof fallback ||
        (typeof setting === "number" && !Number.isFinite(setting))
      )
        return [];
      return [[key, setting]];
    }),
  ) as Partial<Pick<HUDConfig, K>>;
}
function screenSettings(value: unknown): HUDScreenSettings {
  const settings = pickSettings(value, settingKeys);
  const position = settings.floatingPosition;
  if (
    position &&
    (!Number.isFinite(position.x) || !Number.isFinite(position.y))
  )
    delete settings.floatingPosition;
  const opacity = settings.greyNumberOpacity;
  if (opacity !== undefined && (opacity < 0.25 || opacity > 1))
    delete settings.greyNumberOpacity;
  // Dynamic mode (`logos`) was retired: a screen saved in it opens as Simple,
  // at the same edge and place (screen.rs reads it the same way).
  const mode: string | undefined = settings.mode;
  if (mode === "logos") settings.mode = "simple";
  else if (mode !== "notch" && mode !== "simple") delete settings.mode;
  // A screen saved before the dock had a transparency of its own keeps the
  // one it had for both.
  if (
    settings.solidTransparency !== undefined &&
    settings.dockTransparency === undefined
  )
    settings.dockTransparency = settings.solidTransparency;
  // `simpleStyle` took over from `showsRings`: a screen saved with its rings
  // off draws the number alone (plans.rs reads it the same way).
  if (!usageStyle(settings.simpleStyle)) {
    delete settings.simpleStyle;
    if (record(value) && value.showsRings === false)
      settings.simpleStyle = "numbers";
  }
  return settings;
}
export function parseHUDConfigStore(value: unknown): HUDConfigStore | null {
  if (!record(value) || value.version !== 3 || !record(value.screens))
    return null;
  return {
    version: 3,
    global: pickSettings(value.global, globalKeys),
    screens: Object.fromEntries(
      Object.entries(value.screens).map(([id, settings]) => [
        id,
        screenSettings(settings),
      ]),
    ),
  };
}
/** Only data formats actually written by this app are carried. Old shared panel values
 * are copied once to screens that already drew them; subsequent edits are independent. */
export function migrateHUDConfigStore(
  previous: unknown,
  legacy: unknown,
  screens: HUDScreenContext[],
): HUDConfigStore {
  if (record(previous) && previous.version === 2 && record(previous.screens)) {
    const previousScreens = previous.screens;
    const sourceGlobal = record(previous.global)
      ? previous.global
      : Object.values(previousScreens)[0];
    const sharedPanel = record(previous.global)
      ? pickSettings(previous.global, oldSharedPanelKeys)
      : {};
    const ids = new Set([
      ...Object.keys(previousScreens),
      ...screens.map((screen) => screen.id),
    ]);
    return {
      version: 3,
      global: pickSettings(sourceGlobal, globalKeys),
      screens: Object.fromEntries(
        [...ids].map((id) => [
          id,
          { ...screenSettings(previousScreens[id]), ...sharedPanel },
        ]),
      ),
    };
  }
  const previousIndex =
    record(legacy) && Number.isInteger(legacy.monitorIndex)
      ? legacy.monitorIndex
      : 0;
  const previousScreen = screens.find(
    (screen) => screen.monitorIndex === previousIndex,
  );
  return {
    version: 3,
    global: pickSettings(legacy, globalKeys),
    screens:
      record(legacy) && previousScreen
        ? { [previousScreen.id]: screenSettings(legacy) }
        : {},
  };
}
/** One screen's configuration. `glassTint` is the system's own Liquid Glass
 * tint (0 clearest, 1 fully tinted) where it keeps one: with Liquid Glass set
 * to Match system, the screen draws the clear glass at the system's
 * transparency (`glassTransparencyFromTint`), whatever its sliders and style
 * were left at. */
export function getScreenHUDConfig(
  store: HUDConfigStore,
  screen: HUDScreenContext,
  glassTint: number | null = null,
): HUDConfig {
  const isAll = screen.id === "all";
  const layout = isAll
    ? (store.sharedLayout ?? {})
    : (store.layouts?.[screen.id] ?? store.sharedLayout ?? {});
  const hidden = new Set(layout.hiddenSections ?? []);
  const global = pickSettings(store.global, globalKeys);
  const defaults = screenSettings(store.screenDefaults);
  const own = isAll ? {} : screenSettings(store.screens[screen.id]);
  const legacyDockT = own.dockTransparency ?? defaults.dockTransparency;
  const legacySolidT = own.solidTransparency ?? defaults.solidTransparency;
  const hudSurface: HUDSurface = {
    ...(defaults.hudSurface ?? {}),
    ...(own.hudSurface ?? {}),
  };
  if (hudSurface.transparency === undefined && legacyDockT !== undefined) {
    hudSurface.transparency = legacyDockT;
  }
  // The panel's first look lived in its layout's style.
  const legacyStyle = layout.style;
  const legacyPanel: PanelSurface = {
    ...(legacyStyle?.backgroundColor
      ? { appearance: "custom", backgroundColor: legacyStyle.backgroundColor }
      : {}),
    ...(typeof legacyStyle?.backgroundOpacity === "number"
      ? {
          transparency: Number((1 - legacyStyle.backgroundOpacity).toFixed(3)),
        }
      : {}),
    ...(legacyStyle?.backgroundImage
      ? { backgroundImage: legacyStyle.backgroundImage }
      : {}),
    ...(legacyStyle?.backgroundFit
      ? { backgroundFit: legacyStyle.backgroundFit }
      : {}),
    ...(typeof legacyStyle?.backgroundImageOpacity === "number"
      ? { backgroundImageOpacity: legacyStyle.backgroundImageOpacity }
      : {}),
    ...(typeof legacyStyle?.backgroundBlur === "number"
      ? { backgroundBlur: legacyStyle.backgroundBlur }
      : {}),
  };
  const panelSurface: PanelSurface = {
    ...legacyPanel,
    ...(store.sharedPanelSurface ?? {}),
    ...(isAll ? {} : (store.panelSurfaces?.[screen.id] ?? {})),
  };
  if (panelSurface.transparency === undefined && legacySolidT !== undefined) {
    panelSurface.transparency = legacySolidT;
  }
  // Glass that follows the system is clear glass at the system's own tint.
  if (glassTint !== null) {
    const systemSee = glassTransparencyFromTint(glassTint);
    if (hudSurface.glass === "system") hudSurface.transparency = systemSee;
    if (panelSurface.glass === "system") panelSurface.transparency = systemSee;
  }
  return {
    ...defaultHUDConfig,
    ...defaults,
    ...own,
    ...global,
    // A display can reopen under a different compositor. Keep the free
    // position saved for a host that supports it, with its edge as fallback.
    floatingPosition: screen.floatingDrag
      ? (own.floatingPosition ?? null)
      : null,
    // A saved Notch (including a tab dragged out of it) needs a real notch.
    // Keep the dock's edge, offset and appearance on every other screen.
    ...(!screen.notch && { mode: "simple" as const, notchOut: false }),
    hudSurface,
    panelSurface,
    solidTransparency:
      panelSurface.transparency ??
      legacySolidT ??
      defaultHUDConfig.solidTransparency,
    dockTransparency:
      hudSurface.transparency ??
      legacyDockT ??
      defaultHUDConfig.dockTransparency,
    monitorIndex: screen.monitorIndex,
    hasNotch: Boolean(screen.notch),
    notchWidth: screen.notch?.width ?? 0,
    notchHeight: screen.notch?.height ?? 0,
    panelLayout: layout,
    ...(store.layouts || store.sharedLayout
      ? {
          sessionList: !hidden.has("sessions"),
          quotaDetails: !hidden.has("blocks"),
          tokenUsage: !hidden.has("tokens"),
          resetCountdown: layout.countdown ?? true,
          panelWidth: layout.style?.width ?? 540,
          panelOrder: layout.order ?? [],
          panelSections: [
            ...new Set([
              ...(layout.sections ?? []),
              ...defaultHUDConfig.panelSections,
            ]),
          ] as HUDConfig["panelSections"],
          layoutDensity:
            layout.style?.spacing === "compact"
              ? "compact"
              : layout.style?.spacing === "roomy"
                ? "comfortable"
                : "normal",
        }
      : {}),
  };
}
/** This is the only update reducer; a screen edit cannot write another screen's layout. */
export function updateScreenHUDConfig(
  store: HUDConfigStore,
  id: string,
  patch: HUDConfigPatch,
): HUDConfigStore {
  return {
    version: 3,
    global: { ...store.global, ...pickSettings(patch, globalKeys) },
    screens: {
      ...store.screens,
      [id]: { ...store.screens[id], ...screenSettings(patch) },
    },
  };
}
/** Effective global HUD visibility: a session-only override takes precedence
 * over the persisted `settings.hudVisible` preference until the app restarts. */
export function effectiveHudVisible(
  sessionHudVisible: boolean | null | undefined,
  savedHudVisible: boolean | undefined,
): boolean {
  return sessionHudVisible ?? savedHudVisible !== false;
}
