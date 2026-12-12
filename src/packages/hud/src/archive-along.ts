import type { Along } from "@agent-hud/protocol";

/** Whether a client that answers so archives a session too when Agent HUD
 * does, now or later; every other leaves it archived in Agent HUD alone. */
export const goesAlong = (along: Along | undefined) =>
  along === "yes" || along === "whenRunning" || along === "whenFree";
