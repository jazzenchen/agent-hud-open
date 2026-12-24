/* The app's colour-blind setting is put on the document, so every window
 * that opens reads it. */
import { useEffect } from "react";
import type { Snapshot } from "@agent-hud/protocol";

export function useAppearance(snapshot: Snapshot | null) {
  const colorblind = snapshot?.settings.colorblindMode === "on";
  useEffect(() => {
    document.documentElement.dataset.colorblind = colorblind ? "on" : "off";
  }, [colorblind]);
}
