// The sessions the person archived in Agent HUD, and those an agent proposes
// to archive.

/** How a session archived in Agent HUD stands in its own client: that client
 * archived it too, is still to do it (it has the session in use, or does not
 * run), or is not told, so Agent HUD alone has it archived. */
export type InClient = "archived" | "waiting" | "no";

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
}

/** The sessions an agent's card proposes to archive. */
export interface ArchiveProposal {
  /** The agent's reason, in its own words; empty when it gave none. */
  reason: string;
  sessions: (SessionKey & {
    title: string | null;
    client: string | null;
    cwd: string | null;
    /** Its client is told too; without it, Agent HUD alone archives it. */
    passes: boolean;
  })[];
}
