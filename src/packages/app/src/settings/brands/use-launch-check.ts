import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { LaunchCheck } from "@agent-hud/protocol";

/** The check at launch (`native_launch_check`): what Agent HUD puts into
 * each agent, and whether it is there. Null while the first check runs and
 * outside the app; `again` runs it once more. */
export function useLaunchCheck() {
  const [check, setCheck] = useState<LaunchCheck | null>(null);
  const [running, setRunning] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    void invoke<LaunchCheck | null>("native_launch_check", {
      action: "status",
    })
      .then(setCheck)
      .catch(() => undefined);
    const heard = getCurrentWebviewWindow().listen<LaunchCheck>(
      "agents:launch-check",
      (event) => setCheck(event.payload),
    );
    return () => void heard.then((unlisten) => unlisten());
  }, []);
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
  return { check, running, again };
}
