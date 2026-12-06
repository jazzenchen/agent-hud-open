import { useCallback, useEffect, useRef, useState } from "react";
import type { BrandRow, NativeMethod, Snapshot } from "@agent-hud/protocol";
import { knownClients } from "../agents/agent-rows";

/** What `brand_rows` answers for this computer, read when a page opens and
 * whenever what it rests on changes (a switch, a path the person set, a
 * client seen for the first time): first without versions, which only reads
 * the disk, then with them. `recheck` reads the shell's PATH again first.
 * Null until the first answer, and for good where nothing answers it (a
 * browser). */
export function useBrandRows(
  snapshot: Snapshot,
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>,
) {
  const [rows, setRows] = useState<BrandRow[] | null>(null);
  // Nothing answered: the page stops standing in for rows that won't come.
  const [failed, setFailed] = useState(false);
  const [checking, setChecking] = useState(false);
  const latest = useRef(action);
  latest.current = action;
  const known = knownClients(snapshot).join(",");
  // A switch or an engine chosen changes how each thing goes: read again.
  const settings = snapshot.settings;
  const switches = JSON.stringify([
    settings.agentSwitches ?? {},
    settings.agentEngines ?? {},
  ]);
  const turn = useRef(0);
  const load = useCallback(
    async (recheck: boolean) => {
      const mine = ++turn.current;
      const ask = (versions: boolean, again: boolean) =>
        latest.current("brand_rows", {
          known: known ? known.split(",") : [],
          versions,
          recheck: again,
        }) as Promise<BrandRow[]>;
      setChecking(true);
      try {
        for (const versions of [false, true]) {
          const answer = await ask(versions, recheck && !versions);
          if (mine !== turn.current) return;
          setRows(answer);
        }
      } catch {
        // Nothing answers here: the page says so.
        if (mine === turn.current) setFailed(true);
      } finally {
        if (mine === turn.current) setChecking(false);
      }
    },
    [known],
  );
  useEffect(() => {
    void load(false);
  }, [load, switches]);
  return {
    rows,
    /** Still reading the first rows. */
    loading: rows === null && !failed,
    checking,
    recheck: () => load(true),
    reload: () => load(false),
  };
}
