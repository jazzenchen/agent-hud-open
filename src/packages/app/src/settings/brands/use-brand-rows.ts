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
  // Each read without versions, and each with them, counts on its own: a
  // read with versions takes seconds (a script shim answers --version each
  // time), and a newer quick read must not throw its answer away.
  const turn = useRef(0);
  const versionTurn = useRef(0);
  // The newest read with versions that has answered: an older answer that
  // comes later is not laid over it.
  const versionsLanded = useRef(0);
  // The latest versions found, by engine and the path read: laid over any
  // rows shown, those read since without versions too.
  const versions = useRef(new Map<string, string>());
  const withVersions = (answer: BrandRow[]) =>
    answer.map((row) => ({
      ...row,
      engines: row.engines.map((engine) => {
        const install = engine.install;
        const version = install?.path
          ? versions.current.get(
              versionKey(engine.id, engine.kind, install.path),
            )
          : undefined;
        return install && !install.version && version
          ? { ...engine, install: { ...install, version } }
          : engine;
      }),
    }));
  const load = useCallback(
    async (recheck: boolean) => {
      const mine = ++turn.current;
      const ask = (withVersion: boolean, again: boolean) =>
        latest.current("brand_rows", {
          known: known ? known.split(",") : [],
          versions: withVersion,
          recheck: again,
        }) as Promise<BrandRow[]>;
      setChecking(true);
      try {
        const quick = await ask(false, recheck);
        if (mine === turn.current) setRows(withVersions(quick));
        const asked = ++versionTurn.current;
        const full = await ask(true, false);
        if (asked < versionsLanded.current) return;
        versionsLanded.current = asked;
        for (const row of full)
          for (const engine of row.engines) {
            const install = engine.install;
            if (install?.path && install.version)
              versions.current.set(
                versionKey(engine.id, engine.kind, install.path),
                install.version,
              );
          }
        // Its rows where nothing newer came; else the newer, with these
        // versions.
        setRows((shown) =>
          (mine === turn.current && asked === versionTurn.current) || !shown
            ? full
            : withVersions(shown),
        );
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

/** Where a version found is kept: the engine, and the path it was read at. */
function versionKey(id: string, kind: string, path: string) {
  return `${id}:${kind}:${path}`;
}
