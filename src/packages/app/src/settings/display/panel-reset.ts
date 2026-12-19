/* Full reset and Undo patches for the selected screen's panel: layout (all
 * sections, blocks, custom controls, style and filters) plus its own panel
 * surface (background image, colours, glass, transparency and corners). */
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import {
  addedSectionShown,
  addedSections,
  type AddedSection,
} from "@agent-hud/hud/panel/added-sections";
import type { PanelLayout, PanelSurface } from "@agent-hud/protocol";
import type { HUDConfigPatch } from "../../lib/hud-config-store.ts";

/** What "Reset panel" resets the panel's mirrored Settings fields to. */
export const panelLayoutDefault = {
  sessionList: true,
  quotaDetails: true,
  resetCountdown: true,
  tokenUsage: true,
  panelWidth: defaultHUDConfig.panelWidth,
  layoutDensity: defaultHUDConfig.layoutDensity,
  panelSections: defaultHUDConfig.panelSections,
  panelOrder: defaultHUDConfig.panelOrder,
};

/** Resets the scope's whole panel layout to `{}` and clears its own panel
 * surface (a screen follows All screens again; All screens clears its own). */
export function panelResetPatch(): HUDConfigPatch {
  return {
    ...panelLayoutDefault,
    panelLayout: {},
    panelSurface: null,
  };
}

/** Captures the scope's panel state so Undo restores the layout and only the
 * scope's own panel surface (without copying inherited All-screens keys). */
export function panelUndoPatch(
  config: HUDConfig,
  ownPanelSurface?: PanelSurface,
): HUDConfigPatch {
  return {
    sessionList: config.sessionList,
    quotaDetails: config.quotaDetails,
    resetCountdown: config.resetCountdown,
    tokenUsage: config.tokenUsage,
    panelWidth: config.panelWidth,
    layoutDensity: config.layoutDensity,
    panelSections: [...config.panelSections],
    panelOrder: [...config.panelOrder],
    panelLayout: config.panelLayout,
    panelSurface: isEmptyRecord(ownPanelSurface)
      ? null
      : { ...ownPanelSurface },
  };
}

function sameList(
  a: readonly string[] | undefined,
  b: readonly string[],
): boolean {
  return (
    a !== undefined &&
    a.length === b.length &&
    a.every((value, index) => value === b[index])
  );
}

function isEmptyRecord(value: unknown): boolean {
  return (
    value === undefined ||
    (typeof value === "object" &&
      value !== null &&
      !Array.isArray(value) &&
      Object.values(value).every((entry) => entry === undefined))
  );
}

/** Whether a panel layout holds anything beyond the default empty layout,
 * tolerating explicit default fields written before normalization. */
export function isDefaultPanelLayout(layout: PanelLayout | undefined): boolean {
  if (!layout) return true;
  if (addedSections.some((section) => addedSectionShown(layout, section))) {
    return false;
  }
  for (const [key, value] of Object.entries(layout)) {
    if (value === undefined) continue;
    if (key === "order") {
      if (!Array.isArray(value) || value.length > 0) return false;
    } else if (key === "countdown") {
      if (value !== true) return false;
    } else if (key === "sections") {
      if (
        !Array.isArray(value) ||
        !sameList(value as string[], defaultHUDConfig.panelSections)
      ) {
        return false;
      }
    } else if (key === "hiddenSections") {
      if (
        !Array.isArray(value) ||
        !value.every((section) =>
          addedSections.includes(section as AddedSection),
        )
      ) {
        return false;
      }
    } else if (key === "style") {
      if (typeof value !== "object" || value === null) return false;
      for (const [styleKey, styleValue] of Object.entries(
        value as Record<string, unknown>,
      )) {
        if (styleValue === undefined) continue;
        if (styleKey === "spacing" && styleValue === "regular") continue;
        if (styleKey === "separators" && styleValue === true) continue;
        if (styleKey === "width" && styleValue === defaultHUDConfig.panelWidth)
          continue;
        return false;
      }
    } else if (isEmptyRecord(value)) {
      continue;
    } else {
      return false;
    }
  }
  return true;
}

/** Whether the selected scope's panel already matches what Reset produces.
 * Checks `ownPanelSurface` rather than the merged `config.panelSurface` so a
 * screen inheriting All screens' look is not stuck with Reset enabled. */
export function isPanelDefault(
  config: HUDConfig,
  ownPanelSurface?: PanelSurface,
): boolean {
  if (!isEmptyRecord(ownPanelSurface)) return false;
  if (!isDefaultPanelLayout(config.panelLayout)) return false;
  return Object.entries(panelLayoutDefault).every(
    ([key, value]) =>
      JSON.stringify(config[key as keyof typeof panelLayoutDefault]) ===
      JSON.stringify(value),
  );
}
