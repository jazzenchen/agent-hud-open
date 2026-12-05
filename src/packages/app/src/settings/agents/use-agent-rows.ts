import { useCallback, useEffect, useRef, useState } from "react";
import type { AgentRow, NativeMethod, Snapshot } from "@agent-hud/protocol";
import { knownClients } from "./agent-rows";

/** What `agent_rows` answers for this computer, read when the page opens
 * and whenever what it rests on changes (a route, a path the person set, a
 * client seen for the first time): first without versions, which only reads
 * the disk, then with them. `recheck` reads the shell's PATH again first.
 * Null until the first answer, and for good where nothing answers it. */
export function useAgentRows(
  snapshot: Snapshot,
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>,
) {
  const [rows, setRows] = useState<AgentRow[] | null>(null);
  const [checking, setChecking] = useState(false);
  const latest = useRef(action);
  latest.current = action;
  const known = knownClients(snapshot).join(",");
  const routes = snapshot.providers
    .map((provider) => provider.route?.on ?? "")
    .join(",");
  const turn = useRef(0);
  const load = useCallback(
    async (recheck: boolean) => {
      const mine = ++turn.current;
      const ask = (versions: boolean, again: boolean) =>
        latest.current("agent_rows", {
          known: known ? known.split(",") : [],
          versions,
          recheck: again,
        }) as Promise<AgentRow[]>;
      setChecking(true);
      try {
        for (const versions of [false, true]) {
          const answer = await ask(versions, recheck && !versions);
          if (mine !== turn.current) return;
          setRows(answer);
        }
      } catch {
        // No install record here (a browser, an older host): the page shows
        // the snapshot's clients alone.
      } finally {
        if (mine === turn.current) setChecking(false);
      }
    },
    [known],
  );
  useEffect(() => {
    void load(false);
  }, [load, routes]);
  return {
    rows,
    checking,
    recheck: () => load(true),
    reload: () => load(false),
  };
}
