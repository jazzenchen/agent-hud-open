import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { BrandFitting, LaunchCheck, LaunchFix } from "@agent-hud/protocol";

/** How old a check may be when the page opens before it runs again. */
const STALE_MS = 30_000;

/** The check at launch (`native_launch_check`): what Agent HUD puts into
 * each agent, and whether it is there. Null while the first check runs and
 * outside the app; `again` runs it once more. */
export function useLaunchCheck() {
  const [check, setCheck] = useState<LaunchCheck | null>(null);
  const [running, setRunning] = useState(false);
  const again = useCallback(async () => {
    if (!isTauri()) return;
    setRunning(true);
    try {
      setCheck(
        await invoke<LaunchCheck | null>("native_launch_check", {
          action: "run",
        }),
      );
    } finally {
      setRunning(false);
    }
  }, []);
  useEffect(() => {
    if (!isTauri()) return;
    // The last result at once; checked again where it is older than half a
    // minute, since the person may have changed an agent meanwhile.
    void invoke<LaunchCheck | null>("native_launch_check", {
      action: "status",
    })
      .then((last) => {
        setCheck(last);
        const age = last ? Date.now() - Date.parse(last.at) : Infinity;
        if (!(age < STALE_MS)) void again();
      })
      .catch(() => undefined);
    const heard = getCurrentWebviewWindow().listen<LaunchCheck>(
      "agents:launch-check",
      (event) => setCheck(event.payload),
    );
    return () => void heard.then((unlisten) => unlisten());
  }, [again]);
  /** Sets one thing right, checks again, and says what running sessions
   * need now. */
  const fix = useCallback(
    async (brand: string, fitting: BrandFitting, what: LaunchFix) => {
      if (!isTauri()) return null;
      const next = await invoke<LaunchCheck | null>("native_launch_check", {
        action: "fix",
        brand,
        fitting,
        fix: what,
      });
      setCheck(next);
      return next?.after ?? null;
    },
    [],
  );
  return { check, running, again, fix };
}
