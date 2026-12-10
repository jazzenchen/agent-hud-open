import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

/** The system's own Liquid Glass tint, 0 at its clearest to 1 fully tinted
 * (System Settings → Appearance → Liquid Glass), or null where it keeps
 * none. Read again whenever the window comes back, so a tint changed in
 * System Settings meanwhile is the one the sliders start from. */
export function useGlassTint(): number | null {
  const [tint, setTint] = useState<number | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let stale = false;
    const read = () => {
      void invoke<number | null>("system_glass_tint")
        .then((value) => {
          if (!stale) setTint(typeof value === "number" ? value : null);
        })
        .catch(() => undefined);
    };
    read();
    window.addEventListener("focus", read);
    document.addEventListener("visibilitychange", read);
    return () => {
      stale = true;
      window.removeEventListener("focus", read);
      document.removeEventListener("visibilitychange", read);
    };
  }, []);
  return tint;
}
