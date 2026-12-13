import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ArchivedSession,
  ArchivedSessions,
  NativeMethod,
  SessionKey,
  SessionStanding,
} from "@agent-hud/protocol";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;
type Titled = SessionKey & { title: string | null };

/** What was just done with a session, for the line over the list. */
export type ArchiveNote =
  | { kind: "archiving"; session: Titled }
  | { kind: "archived"; session: ArchivedSession }
  /** Its own client archived it and did not restore it. */
  | { kind: "notRestored"; session: SessionStanding }
  | { kind: "failed"; reason: string };

/** How many archived sessions are read first; each "more" doubles it. */
const FIRST = 50;

const message = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

export const sameSession = (a: SessionKey, b: SessionKey) =>
  a.source === b.source && a.id === b.id;
const keyOf = ({ source, id }: SessionKey) => `${source}/${id}`;

/** The archived sessions a search finds, read again as they change
 * (`revision`), and what archiving a session does, archiving and restoring
 * one: all of it the computer's word (`session_action`). */
export function useArchive(
  revision: string,
  active: boolean,
  search: string,
  action: Action,
) {
  const actionRef = useRef(action);
  actionRef.current = action;
  const [list, setList] = useState<ArchivedSessions | null>(null);
  const [limit, setLimit] = useState(FIRST);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<ArchiveNote | null>(null);
  const [restoring, setRestoring] = useState<SessionKey[]>([]);
  const [looks, setLooks] = useState<Record<string, SessionStanding>>({});
  useEffect(() => setLimit(FIRST), [search]);
  useEffect(() => {
    if (!active) return;
    let stale = false;
    const read = async () => {
      try {
        const next = (await actionRef.current("session_action", {
          action: "list",
          limit,
          search,
        })) as ArchivedSessions;
        if (stale) return;
        setList(next);
        setError(null);
        // The line follows its session: its client may have archived it
        // since, and a restored one has nothing left to say.
        if (search) return;
        setNote((shown) => {
          if (shown?.kind !== "archived") return shown;
          const now = next.sessions.find((row) =>
            sameSession(row, shown.session),
          );
          return now ? { kind: "archived", session: now } : null;
        });
      } catch (failure) {
        if (!stale) setError(message(failure));
      }
    };
    const timer = window.setTimeout(() => void read(), search ? 80 : 0);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [revision, active, limit, search]);

  const ask = useCallback(
    async (
      what: "look" | "archive" | "restore",
      session: SessionKey,
      hereOnly = false,
    ) => {
      const answer = (await actionRef.current("session_action", {
        action: what,
        sessions: [{ source: session.source, id: session.id }],
        ...(hereOnly && { hereOnly }),
      })) as { sessions: SessionStanding[] };
      return answer.sessions[0];
    },
    [],
  );

  /** Asks what archiving `session` does, for its button to say; asked each
   * time it is pointed at, since its client may have started or quit. What
   * was said before stands until then. */
  const look = useCallback(
    async (session: SessionKey) => {
      const told = await ask("look", session).catch(() => undefined);
      if (told) setLooks((all) => ({ ...all, [keyOf(session)]: told }));
      return told;
    },
    [ask],
  );

  /** Archives `session` in its client too, or in Agent HUD alone, as the
   * person chose (`ArchiveMenu`). */
  const archive = useCallback(
    async (session: Titled, hereOnly: boolean) => {
      setNote({ kind: "archiving", session });
      try {
        const done = await ask("archive", session, hereOnly);
        setNote((shown) => {
          // Another session was archived meanwhile: its line stays.
          if (
            shown?.kind !== "archiving" ||
            !sameSession(shown.session, session)
          )
            return shown;
          return done?.archived
            ? { kind: "archived", session: done as unknown as ArchivedSession }
            : null;
        });
      } catch (failure) {
        setNote({ kind: "failed", reason: message(failure) });
      }
    },
    [ask],
  );
  const cannot = useCallback(
    (reason: string) => setNote({ kind: "failed", reason }),
    [],
  );

  const restore = useCallback(
    async (session: SessionKey) => {
      setRestoring((keys) => [...keys, session]);
      try {
        const now = await ask("restore", session);
        setNote((shown) => {
          if (now?.archived) return { kind: "notRestored", session: now };
          return shown?.kind === "archived" &&
            sameSession(shown.session, session)
            ? null
            : shown;
        });
      } catch (failure) {
        setNote({ kind: "failed", reason: message(failure) });
      } finally {
        setRestoring((keys) =>
          keys.filter((other) => !sameSession(other, session)),
        );
      }
    },
    [ask],
  );

  const dismiss = useCallback(() => setNote(null), []);
  return {
    list,
    more: () => setLimit((shown) => shown * 2),
    look,
    /** What archiving a session does; undefined until `look` has it. */
    looked: (session: SessionKey) => looks[keyOf(session)],
    error,
    note,
    dismiss,
    archive,
    /** Says why a session could not be archived. */
    cannot,
    restore,
    /** Whether a session is being restored now. */
    isRestoring: (session: SessionKey) =>
      restoring.some((key) => sameSession(key, session)),
  };
}
export type SessionArchive = ReturnType<typeof useArchive>;
