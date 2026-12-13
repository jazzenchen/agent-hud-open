import type { Along, ArchiveProposal } from "@agent-hud/protocol";

/** Whether a client that answers so archives a session too when Agent HUD
 * does, now or later; every other leaves it archived in Agent HUD alone. */
export const goesAlong = (along: Along | undefined) =>
  along !== undefined && along !== "needsPlugin" && along !== "no";

/** Whether such a client does it only later: once it is open, or lets go. */
export const waits = (along: Along | undefined) =>
  along === "whenRunning" || along === "whenFree";

/** What the clients do besides archiving `sessions`: how many worktrees they
 * delete, and the side sessions not among them that they archive along. */
export function besidesArchiving(sessions: ArchiveProposal["sessions"]) {
  const listed = new Set(sessions.map(({ id }) => id));
  const taken = sessions.flatMap(({ along, takes }) =>
    goesAlong(along) && takes ? [takes] : [],
  );
  const side = new Map(
    taken
      .flatMap(({ sessions: along }) => along)
      .filter(({ id }) => !listed.has(id))
      .map((session) => [session.id, session]),
  );
  return {
    worktrees: taken.filter(({ worktree }) => worktree).length,
    sessions: [...side.values()],
  };
}
