// The sessions the person archived in Agent HUD, and those an agent proposes
// to archive.

/** How a session archived in Agent HUD stands in its own client: archived
 * there too; still to be, as that client has it in use (`inUse`), does not run
 * or did not answer (`waiting`); or in Agent HUD alone, as that client was
 * told and did not (`refused`) or cannot be told (`no`). */
export type InClient =
  "archived" | "inUse" | "notRunning" | "waiting" | "refused" | "no";

/** Whether a client archives a session too when Agent HUD does, as it stands
 * before: `yes`, once it runs, once it lets go of that session, not without
 * Agent HUD's plugin in it, or never. The computer decides by it. */
export type Along = "yes" | "whenRunning" | "whenFree" | "needsPlugin" | "no";

/** A client whose sessions Agent HUD reads: its agent (a session's
 * `source`), its own name, and whether it archives along. */
export interface ArchivingClient {
  agent: string;
  name: string;
  along: Along;
}

/** A session by its agent and its id. */
export interface SessionKey {
  source: string;
  id: string;
}

export interface ArchivedSession extends SessionKey {
  title: string | null;
  client: string | null;
  cwd: string | null;
  project: string | null;
  model: string | null;
  lastMessageAt: string | null;
  archivedAt: string;
  inClient: InClient;
}

/** What the `archive` request's `list` answers, the latest archived first,
 * and its `archive`, with the sessions just archived alone. */
export interface ArchivedSessions {
  sessions: ArchivedSession[];
  /** With `list`: every client, and whether it archives along. */
  agents?: ArchivingClient[];
}

/** The sessions an agent's card proposes to archive. */
export interface ArchiveProposal {
  /** The agent's reason, in its own words; empty when it gave none. */
  reason: string;
  sessions: (SessionKey & {
    title: string | null;
    client: string | null;
    cwd: string | null;
    /** Its agent's name. */
    agent: string;
    along: Along;
  })[];
}
