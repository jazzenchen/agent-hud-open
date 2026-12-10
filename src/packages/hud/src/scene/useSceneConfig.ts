import { useMemo } from "react";
import { defaultHUDConfig, drawnConfig, type HUDConfig } from "../model";
import type { HUDDragPreview, HUDDragStartArgs } from "./useHUDDrag";
import { glassLook } from "./hud-ground";
import { useReducesTransparency } from "./useReducesTransparency";

/** A scene's configuration: the screen's own over the defaults, as the HUD
 * draws it (`sourceConfig`: a Simple dock resting in the notch draws as the
 * notch, and Liquid Glass's transparencies as `glassLook` scales them), then with a drag's preview over it (`config`). Only a Simple dock
 * is `movable`: a Notch HUD stays in the notch, and dragging never switches
 * the mode the person chose. */
export function useSceneConfig(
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
  const config = useMemo(
    () => ({ ...sourceConfig, ...dragPreview }),
    [sourceConfig, dragPreview],
  );
  return {
    sourceConfig,
    config,
    movable: chosen.mode === "notch" ? undefined : onDragStart,
  };
}
