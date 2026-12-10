import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { GlassMotion, GlassShape } from "@agent-hud/hud/PanelContext";

function lay(
  name: string,
  shape: GlassShape | null,
  dark: boolean,
  clear: boolean,
  visible = true,
  motion?: GlassMotion,
) {
  return invoke<boolean>("hud_glass", {
    key: name,
    shape,
    dark,
    clear,
    visible,
    motion: motion ?? null,
  });
}

/** The HUD's glass service, once the host has said it has glass (asking it
 * to take away a glass that is not there); undefined elsewhere. */
export function useHUDGlassService(surface: boolean) {
  const [there, setThere] = useState(false);
  useEffect(() => {
    if (!surface || !isTauri()) return;
    let stale = false;
    void lay("panel", null, false, false)
      .then((has) => {
        if (!stale) setThere(has);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [surface]);
  return there ? lay : undefined;
}
