// What a screen's HUD draws, as against the mode the person chose for it.
import type { HUDConfig } from "./model.ts";

/** Whether a dock rests in the notch: on the top edge of a notched screen,
 * in the middle, where the host puts one dropped on the notch (snap.rs). */
export function restsInNotch(
  config: Pick<HUDConfig, "hasNotch" | "edge" | "offset">,
): boolean {
  return (
    config.hasNotch &&
    config.edge === "top" &&
    Math.abs(config.offset - 0.5) < 1e-6
  );
}

/** What the HUD draws: the mode the person chose, except that a Simple dock
 * resting in the notch draws as the notch until it is dragged out (the
 * host's `Screen::mode`), and a Notch dragged out of the notch draws at its
 * edge as a dock folded for good to its logos, in the notch's look: black,
 * with the notch's shoulders and glow. Dragging never changes the chosen
 * mode. */
export function drawnConfig<T extends HUDConfig>(config: T): T {
  if (config.mode === "simple" && restsInNotch(config))
    return { ...config, mode: "notch" };
  if (config.mode === "notch" && config.notchOut)
    return {
      ...config,
      mode: "simple",
      notchDocked: true,
      autoHide: true,
      restStyle: "logos",
      dockTransparency: 0,
    };
  return config;
}
