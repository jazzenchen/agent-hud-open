import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { APART } from "@agent-hud/ui/lib/leaving";
import { useLeaving } from "@agent-hud/ui/components/moving-row";
import {
  useBecause,
  useInClient,
  useNotRestored,
} from "../sessions/archive-words";
import { rowKey, type ListedRow } from "./listed-rows";
import type {
  ArchivedSession,
  ArchivedSessions,
  NativeMethod,
  Session,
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
const keyOfRow = ({ session }: ListedRow) => rowKey(session);

/** The archived sessions a search finds, read again as they change
 * (`revision`), and what archiving a session does, archiving and restoring
 * one: all of it the computer's word (`session_action`). `listed` is the list
 * a session leaves as it is archived, and comes back to. */
export function useArchive(
  revision: string,
  active: boolean,
  search: string,
  action: Action,
  listed: ListedRow[],
) {
  const t = useT();
  const because = useBecause();
  const inClient = useInClient();
  const notRestored = useNotRestored();
  // The rows that are leaving the list, or the archive, and how far each is.
  const leaving = useLeaving<ListedRow>(keyOfRow);
  const restoring = useLeaving<ArchivedSession>(rowKey);
  useEffect(() => leaving.seen(listed), [leaving, listed]);
  const rows = leaving.shown(listed);
  const rowsRef = useRef(rows);
  rowsRef.current = rows;
  // What is said to someone who hears the page.
  const [spoken, setSpoken] = useState("");
  const actionRef = useRef(action);
  actionRef.current = action;
  const [list, setList] = useState<ArchivedSessions | null>(null);
  const [limit, setLimit] = useState(FIRST);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<ArchiveNote | null>(null);
  const [busy, setBusy] = useState<SessionKey[]>([]);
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
      if (told) setLooks((all) => ({ ...all, [rowKey(session)]: told }));
      return told;
    },
    [ask],
  );

  const archivedRows = list?.sessions ?? null;
  useEffect(() => {
    if (archivedRows) restoring.seen(archivedRows);
  }, [restoring, archivedRows]);
  const named = (session: Titled) => session.title || t("Untitled session");

  /** Archives `session` in its client too, or in Agent HUD alone, as the
   * person chose (`ArchiveMenu`). Its row is struck as it is asked, and
   * leaves by what comes of it. */
  const archive = async (session: Titled, hereOnly: boolean) => {
    const name = named(session);
    const row = (key: SessionKey) =>
      rowsRef.current.find((each) => sameSession(each.session, key));
    setSpoken(t("Archiving {{name}}", { name }));
    setNote(null);
    // One the list does not show is struck in its own page's title alone.
    const own = { session: session as Session, day: null, list: "" };
    leaving.start(row(session) ?? own, rowsRef.current);
    // The finished side sessions its client archives along leave with it,
    // each a little after the one before.
    const side = hereOnly
      ? []
      : (looks[rowKey(session)]?.takes?.sessions ?? []);
    const along = side.flatMap(
      ({ id }) => row({ source: session.source, id }) ?? [],
    );
    along.forEach((each, at) =>
      leaving.start(each, rowsRef.current, { late: APART * (at + 1) }),
    );
    let done: SessionStanding | undefined;
    let reason = "";
    try {
      done = await ask("archive", session, hereOnly);
    } catch (failure) {
      reason = message(failure);
    }
    const there = done?.inClient === "archived";
    leaving.answer(
      rowKey(session),
      done?.archived ? { leaves: true, why: because(done) } : { leaves: false },
    );
    // Only its client archives them, and only with it.
    along.forEach((each, at) =>
      setTimeout(
        () => leaving.answer(keyOfRow(each), { leaves: there }),
        APART * (at + 1),
      ),
    );
    if (done?.archived) {
      const shown = done as unknown as ArchivedSession;
      setNote({ kind: "archived", session: shown });
      setSpoken(`${name}: ${inClient(shown)}`);
    } else {
      reason ||= t("This session can't be archived");
      setNote({ kind: "failed", reason });
      setSpoken(`${name}: ${reason}`);
    }
  };
  const cannot = useCallback(
    (reason: string) => setNote({ kind: "failed", reason }),
    [],
  );

  const restore = async (session: Titled) => {
    const name = named(session);
    const key = rowKey(session);
    setSpoken(t("Restoring {{name}}", { name }));
    setBusy((keys) => [...keys, session]);
    const row = archivedRows?.find((each) => sameSession(each, session));
    if (row)
      restoring.start(row, restoring.shown(archivedRows!), { struck: false });
    let failed: ArchiveNote | null = null;
    let said = t("Restored {{name}}", { name });
    try {
      const now = await ask("restore", session);
      if (now?.archived) {
        failed = { kind: "notRestored", session: now };
        said = `${name}: ${notRestored(now)}`;
      }
    } catch (failure) {
      failed = { kind: "failed", reason: message(failure) };
      said = `${name}: ${failed.reason}`;
    }
    restoring.answer(key, { leaves: !failed });
    if (!failed) leaving.expect(key);
    setNote(
      (shown) =>
        failed ??
        (shown?.kind === "archived" && sameSession(shown.session, session)
          ? null
          : shown),
    );
    setSpoken(said);
    setBusy((keys) => keys.filter((other) => !sameSession(other, session)));
  };

  const dismiss = useCallback(() => setNote(null), []);
  return {
    list,
    /** The list's rows, those leaving it in their places; how each stands. */
    rows,
    leaving,
    /** The same of the archive. */
    archivedRows: archivedRows && restoring.shown(archivedRows),
    restoring,
    spoken,
    more: () => setLimit((shown) => shown * 2),
    look,
    /** What archiving a session does; undefined until `look` has it. */
    looked: (session: SessionKey) => looks[rowKey(session)],
    error,
    note,
    dismiss,
    archive,
    /** Says why a session could not be archived. */
    cannot,
    restore,
    /** Whether a session is being restored now. */
    isRestoring: (session: SessionKey) =>
      busy.some((key) => sameSession(key, session)),
  };
}
export type SessionArchive = ReturnType<typeof useArchive>;
