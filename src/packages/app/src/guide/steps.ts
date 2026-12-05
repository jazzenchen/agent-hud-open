// The tour's steps in Settings: the two pages worth a stop. Hooks, plugins
// and HUD tools go into every agent by themselves now, so no step turns
// them on. A product build adds its own after these
// (`ProductGuide.steps`).
import type { SettingsStep } from "./plan";

/** Marks English text as a catalog key; the guide translates it where it
 * shows it. */
const t = (key: string) => key;

export const openSettingsSteps: SettingsStep[] = [
  {
    id: "display-page",
    page: "display",
    // The screen picker shows only with more than one screen.
    anchor: "screen-picker hud-mode",
    title: t("How the HUD looks"),
    body: t("Each screen gets its own style, size and effects."),
  },
  {
    id: "agents-page",
    page: "messages",
    anchor: "agents-list",
    title: t("Agents"),
    body: t(
      "Each agent has a page of its own: turn it on or off here, and see what Agent HUD found of it.",
    ),
  },
];
