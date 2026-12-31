import { useEffect, useRef, useState } from "react";
import type { NativeMethod } from "@agent-hud/protocol";

/** The least time between a request and the next for newer data. */
const SPACING_MS = 1_500;

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;

/** Core's answer to `method` with `params` while `active`, asked again when
 * `refresh` changes. The last answer stays while new params are asked,
 * flagged `pending`. An answer to other params is dropped. A new `refresh`
 * while a request for the same params is out does not drop it: its answer
 * shows and the next request leaves as it lands. So while the history is
 * read and the ledger changes every few seconds, the page fills in as the
 * reading goes, rather than only once it stops. A failure keeps the last
 * answer, and its error stands only while the params are the same. */
export function useCoreQuery<T>(
  action: Action,
  /** A different scope invalidates even the last displayed answer. */
  query: NativeMethod | { method: NativeMethod; scope: string },
  params: object,
  active: boolean,
  refresh?: unknown,
  /** The part of the params whose change leaves the shown answer outdated
   * (the filters, not an end that moves with the clock); all of them when
   * left out. */
  filters?: string,
) {
  const method = typeof query === "string" ? query : query.method;
  const scope = typeof query === "string" ? undefined : query.scope;
  const actionRef = useRef(action);
  actionRef.current = action;
  const [answer, setAnswer] = useState<{
    data: T;
    scope?: string;
    filters: string;
    ms: number;
  } | null>(null);
  const answered = answer?.scope === scope ? answer : null;
  const [failure, setFailure] = useState<{
    key: string;
    message: string;
  } | null>(null);
  const [fetching, setFetching] = useState(active);
  // Another round once a request lands that a newer refresh outdated.
  const [round, setRound] = useState(0);
  const payload = JSON.stringify(params);
  const key = JSON.stringify([scope, payload]);
  const asked = filters ?? key;
  const wanted = useRef({ method, key, refresh, active, asked });
  wanted.current = { method, key, refresh, active, asked };
  const out = useRef<{ method: string; key: string; refresh: unknown } | null>(
    null,
  );
  useEffect(() => {
    if (!active) return;
    if (out.current?.method === method && out.current.key === key) return;
    const request = { method, key, refresh, asked: wanted.current.asked };
    out.current = request;
    const same = () =>
      wanted.current.method === request.method &&
      wanted.current.key === request.key;
    const started = Date.now();
    setFetching(true);
    void actionRef
      .current(method, JSON.parse(payload))
      .then((value) => {
        if (!same() || out.current !== request) return;
        setAnswer({
          data: value as T,
          scope,
          filters: request.asked,
          ms: Date.now() - started,
        });
        setFailure(null);
      })
      .catch((error: unknown) => {
        if (!same() || out.current !== request) return;
        setFailure({
          key,
          message: error instanceof Error ? error.message : String(error),
        });
      })
      .finally(() => {
        if (out.current !== request) return;
        out.current = null;
        if (!same()) return;
        // The next round leaves at least 1.5 s after this one did, so a
        // ledger read in a hurry is not asked again on every pass.
        if (wanted.current.active && wanted.current.refresh !== request.refresh)
          window.setTimeout(
            () => setRound((value) => value + 1),
            Math.max(0, SPACING_MS - (Date.now() - started)),
          );
        else setFetching(false);
      });
  }, [method, key, payload, scope, active, refresh, round]);
  const error = failure?.key === key ? failure.message : null;
  return {
    data: answered?.data ?? null,
    error,
    fetching,
    /** `data` answers older filters and the answer to these is still out.
     * False before the first answer, and while only the clock moved. */
    pending:
      active &&
      answered !== null &&
      answered.filters !== asked &&
      error === null,
    /** How long the last answer took, ms: what the next is expected to. */
    expected: answered?.ms ?? null,
  };
}
