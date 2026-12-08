import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

/** The glass this computer draws behind see-through windows and the HUD's
 * pieces: Liquid Glass (macOS 26 and later), frosted Acrylic (Windows), or
 * none. The glass switch is offered only where there is one. */
export type GlassKind = "liquid" | "frosted";

export function useGlassAvailable() {
  const [kind, setKind] = useState<GlassKind | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let stale = false;
    void invoke<GlassKind | null>("glass_available")
      .then((has) => {
        if (!stale) setKind(has);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, []);
  return kind;
}
