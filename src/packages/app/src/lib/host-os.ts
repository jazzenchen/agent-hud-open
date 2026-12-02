/* Which computer the app runs on, for words that differ by system: the Mac
 * has Option and a menu bar; Windows and Linux have Alt and a tray. */
import type { Snapshot } from "@agent-hud/protocol";

/** Mac words unless the runtime says Windows or Linux, as a demo or a
 * runtime that has not said keeps them. */
export function usesMacWords(snapshot: Snapshot | null | undefined) {
  const os =
    snapshot?.connection.platformCapabilities?.os ??
    snapshot?.connection.platform;
  return os !== "windows" && os !== "linux";
}
