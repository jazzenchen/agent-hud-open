// The archived sessions, what may be done with one, and the sessions an agent
// proposes to archive.

/** How an archived session stands in its own client: archived there, whoever
 * asked for it; still to be, as that client has it in use (`inUse`), does not
 * run or did not answer (`waiting`); or in Agent HUD alone, as that client
 * would not (`refused`) or has no way to (`no`). */
export type InClient =
  "archived" | "inUse" | "notRunning" | "waiting" | "refused" | "no";

/** Whether a client archives a session too when Agent HUD does, as it stands
 * before: `yes`, once it runs, once it lets go of that session, not without
 * Agent HUD's plugin in it, or never. The computer decides by it. */
export type Along = "yes" | "whenRunning" | "whenFree" | "needsPlugin" | "no";
/** What such a client waits for, where known: another session open in it
 * (with `whenRunning`), or the program that has the session open (with
 * `whenFree`). */
export type WaitsFor = "session" | "codexApp" | "codexCli";

/** What archiving one session does, before it is done: whether its client
 * archives it too, as codes the windows word (`archive-ways`). */
export interface ArchiveWays {
  along: Along;
  waitsFor?: WaitsFor | null;
  /** The way its client is asked (`WayIn` in the engine), and why it is not
   * where it never is (`Cannot`). One nobody here knows has a line too. */
  wayIn?: string | null;
  cannot?: string | null;
  /** The client that archives it, by name ("Claude Desktop"). */
  archiver: string;
  /** The session's own client, which may be another ("Claude Code"). */
  clientName?: string;
  /** The command that opens the session there again, where one does. */
  reopens?: string | null;
}

/** A client whose sessions Agent HUD reads: its agent (a session's
 * `source`), its own name, and whether it archives along. */
export interface ArchivingClient {
  agent: string;
  name: string;
  along: Along;
  waitsFor?: WaitsFor | null;
}

/** A session by its agent and its id. */
export interface SessionKey {
  source: string;
  id: string;
}

/** What a client does besides archiving a session: deletes a worktree made
 * for it, unless something uncommitted is in it, and archives these sessions
 * along, which came from it and have finished. */
export interface ArchiveTakes {
  worktree: boolean;
  sessions: { id: string; title: string | null }[];
}

export interface ArchivedSession extends SessionKey {
  title: string | null;
  client: string | null;
  cwd: string | null;
  project: string | null;
  model: string | null;
  lastMessageAt: string | null;
  /** The client that archives it, by name ("Claude Desktop"). */
  archiver: string;
  /** Null where its client archived it and does not say when. */
  archivedAt: string | null;
  inClient: InClient;
  /** Why its client did not archive it: a code `useInClient` words, else that
   * client's own words. */
  said?: string;
  /** Whether it can be restored from here. */
  restores: boolean;
}

/** What the `session_action` request's `list` (`limit`, `search`) answers, the
 * latest archived first. */
export interface ArchivedSessions {
  sessions: ArchivedSession[];
  /** How many there are, beyond `limit` too. */
  total: number;
  /** Every client, and whether it archives along. */
  agents: ArchivingClient[];
}

/** What came of an action on a session, the same for every agent: not now
 * (`later`, with `why`), as its agent would not, or as it has no such thing. */
export interface SessionCame {
  came: "done" | "later" | "refused" | "unsupported";
  why?: "inUse" | "notRunning" | "noAnswer";
  said?: string;
}

/** One session of an action's answer: what came of it, and how it stands. */
export type SessionStanding = SessionCame &
  Omit<ArchivedSession, "archivedAt" | "inClient" | "restores"> &
  ArchiveWays & {
    archived: boolean;
    inClient?: InClient;
    restores?: boolean;
    takes: ArchiveTakes | null;
  };

/** The sessions an agent's card proposes to archive. */
export interface ArchiveProposal {
  /** How far the sessions the person confirmed are, while the card shows it:
   * those they chose, and which of them are archived. */
  progress?: {
    chosen: SessionKey[];
    hereOnly: boolean;
    archived: SessionKey[];
  };
  /** The agent's reason, in its own words; empty when it gave none. */
  reason: string;
  sessions: (SessionKey &
    ArchiveWays & {
      title: string | null;
      client: string | null;
      cwd: string | null;
      /** Its agent's name. */
      agent: string;
      takes?: ArchiveTakes | null;
    })[];
}
