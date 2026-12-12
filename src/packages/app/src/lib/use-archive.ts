import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ArchivedSession,
  ArchivedSessions,
  NativeMethod,
  SessionKey,
} from "@agent-hud/protocol";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;

/** What was just done with a session, for the line over the list. */
export type ArchiveNote =
  | { kind: "archiving"; session: SessionKey; title: string }
  | { kind: "archived"; session: ArchivedSession }
  | { kind: "failed"; reason: string };

const message = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

export const sameSession = (a: SessionKey, b: SessionKey) =>
  a.source === b.source && a.id === b.id;

/** The sessions archived in Agent HUD, read again as they change
 * (`revision`, the snapshot's), and archiving and restoring one. */
export function useArchive(
  revision: number | undefined,
  active: boolean,
  action: Action,
) {
  const actionRef = useRef(action);
  actionRef.current = action;
  const [sessions, setSessions] = useState<ArchivedSession[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<ArchiveNote | null>(null);
  const [restoring, setRestoring] = useState<SessionKey[]>([]);
  useEffect(() => {
    if (!active) return;
    let stale = false;
    void actionRef.current("archive", { action: "list" }).then(
      (value) => {
        if (stale) return;
        const next = (value as ArchivedSessions).sessions;
        setSessions(next);
        setError(null);
        // The line follows its session: its client may have archived it
        // since, and a restored one has nothing left to say.
        setNote((shown) => {
          if (shown?.kind !== "archived") return shown;
          const now = next.find((row) => sameSession(row, shown.session));
          return now ? { kind: "archived", session: now } : null;
        });
      },
      (failure: unknown) => {
        if (!stale) setError(message(failure));
      },
    );
    return () => {
      stale = true;
    };
  }, [revision, active]);

  const archive = useCallback(async (session: SessionKey, title: string) => {
    const key = { source: session.source, id: session.id };
    setNote({ kind: "archiving", session: key, title });
    try {
      const done = (await actionRef.current("archive", {
        action: "archive",
        sessions: [key],
      })) as ArchivedSessions;
      setNote((shown) => {
        // Another session was archived meanwhile: its line stays.
        if (shown?.kind !== "archiving" || !sameSession(shown.session, key))
          return shown;
        const row = done.sessions[0];
        return row ? { kind: "archived", session: row } : null;
      });
    } catch (failure) {
      setNote({ kind: "failed", reason: message(failure) });
    }
  }, []);

  const restore = useCallback(async (session: SessionKey) => {
    const key = { source: session.source, id: session.id };
    setRestoring((keys) => [...keys, key]);
    try {
      await actionRef.current("archive", {
        action: "restore",
        sessions: [key],
      });
      setNote((shown) =>
        shown?.kind === "archived" && sameSession(shown.session, key)
          ? null
          : shown,
      );
    } catch (failure) {
      setNote({ kind: "failed", reason: message(failure) });
    } finally {
      setRestoring((keys) => keys.filter((other) => !sameSession(other, key)));
    }
  }, []);

  const dismiss = useCallback(() => setNote(null), []);
  return {
    sessions,
    error,
    note,
    dismiss,
    archive,
    restore,
    /** Whether a session is being restored now. */
    isRestoring: (session: SessionKey) =>
      restoring.some((key) => sameSession(key, session)),
    isArchived: (session: SessionKey) =>
      sessions?.some((row) => sameSession(row, session)) ?? false,
  };
}
export type SessionArchive = ReturnType<typeof useArchive>;
