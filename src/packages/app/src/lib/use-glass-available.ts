import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

/** Whether this computer has Liquid Glass (macOS 26 and later), which Clear
 * glass chooses the kind of. */
export function useGlassAvailable() {
  const [available, setAvailable] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    let stale = false;
    void invoke<boolean>("glass_available")
      .then((has) => {
        if (!stale) setAvailable(has);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, []);
  return available;
}
