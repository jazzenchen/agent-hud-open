import { useMemo } from "react";
import type { Snapshot } from "@agent-hud/protocol";
import {
  configuredVendors,
  defaultHUDConfig,
  drawnConfig,
  type HUDConfig,
} from "../model";
import type { HUDDragPreview, HUDDragStartArgs } from "./useHUDDrag";
import { glassLook } from "./hud-ground";
import { useReducesTransparency } from "./useReducesTransparency";

/** A scene's configuration: the screen's own over the defaults, as the HUD
 * draws it (`sourceConfig`: a Simple dock resting in the notch draws as the
 * notch, and solid under Reduce Transparency, `glassLook`), then with a
 * drag's preview over it (`config`). Both modes are `movable`: a Notch
 * dragged out keeps its look at its edge, and dragging never switches the
 * mode the person chose. */
export function useSceneConfig(
  snapshot: Snapshot,
  supplied: HUDConfig,
  dragPreview: HUDDragPreview | null | undefined,
  onDragStart?: (args: HUDDragStartArgs) => void | Promise<void>,
) {
  const chosen = useMemo(
    () => ({ ...defaultHUDConfig, ...supplied }),
    [supplied],
  );
  const reduces = useReducesTransparency();
  const sourceConfig = useMemo(
    () => glassLook(drawnConfig(chosen), reduces),
    [chosen, reduces],
  );
  // While dragged, a chosen Notch previews where it would land: home in the
  // notch, or out of it with the notch's look (`notchOut`).
  const config = useMemo(() => {
    if (!dragPreview) return sourceConfig;
    if (chosen.mode !== "notch") return { ...sourceConfig, ...dragPreview };
    const { mode, ...place } = dragPreview;
    return glassLook(
      drawnConfig({ ...chosen, ...place, notchOut: mode === "simple" }),
      reduces,
    );
  }, [chosen, sourceConfig, dragPreview, reduces]);
  const vendors = useMemo(
    () => configuredVendors(snapshot, config),
    [snapshot, config.mode, config.panelLayout.order, config.panelLayout.hud],
  );
  return {
    vendors,
    sourceConfig,
    config,
    chosenMode: chosen.mode,
    movable: onDragStart,
  };
}
