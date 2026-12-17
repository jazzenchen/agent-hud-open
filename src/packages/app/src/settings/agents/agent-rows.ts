// Settings → Agents lists one row for each agent, whatever its clients:
// what the runtime found of it on this computer (`agent_rows`) joined with
// the switches its clients have in the snapshot. A client's switch is still
// saved under the client's own id, so a row is on while any of its clients
// is, and turning the row on or off writes every one of them.
import type {
  AgentRow,
  ClientRow,
  Provider,
  Quota,
  Snapshot,
} from "@agent-hud/protocol";

export type AgentClient = AgentRow["clients"][number] & {
  /** Its row in the snapshot; a client another one shares an id with (an
   * IDE and a command line under one id) has the same row. */
  row?: ClientRow;
};
/** Where an agent stands on this computer: Agent HUD talks to it, only
 * reads its quota and sessions, or found nothing of it. */
export type Standing = "talks" | "readOnly" | "missing";
export interface AgentItem {
  id: string;
  name: string;
  group: string;
  groupName: string;
  clients: AgentClient[];
  /** The snapshot's clients of this agent, each once. */
  rows: ClientRow[];
  enabled: boolean;
  standing: Standing;
  /** Its command line is tried before its apps for a new session. */
  cliFirst: boolean;
  /** It takes a message only when one of its turns ends. */
  turnEndOnly: boolean;
  abilities: AgentRow["abilities"];
  /** Why its ACP server cannot be driven now; null while it can. */
  acpOff: string | null;
  source?: Provider;
}

/** The clients the snapshot knows to be here, for `agent_rows`' `known`:
 * one seen by its sessions or its folder counts though no program of it
 * was found. */
export function knownClients(snapshot: Snapshot): string[] {
  return (snapshot.clients ?? [])
    .filter((client) => client.detected)
    .map((client) => client.id);
}

/** A row for an agent before `agent_rows` answers, and where nothing
 * answers it (a browser): its clients as the snapshot lists them, with no
 * install record. */
function fallback(agent: string, rows: ClientRow[], name: string): AgentRow {
  const talks = rows.some(
    (row) => row.detected && (row.features ?? []).includes("talk"),
  );
  return {
    id: agent,
    name,
    group: rows[0]?.group ?? agent,
    groupName: rows[0]?.groupName ?? "",
    smart: "desktop",
    talks,
    wakes: talks,
    clients: rows.map((row) => ({
      id: row.id,
      kind: /-desktop$/.test(row.id)
        ? "desktop"
        : /-ide$/.test(row.id)
          ? "ide"
          : "cli",
      name: row.name,
      here: row.detected,
      install: null,
      pathSettable: false,
      command: null,
      installPage: null,
      needsVersion: null,
    })),
    abilities: [],
  };
}

/** Whether a quota or a balance of `source` was read. */
function quotaRead(snapshot: Snapshot, source: Provider | undefined) {
  return (
    source?.accountStatus?.status === "ready" ||
    (snapshot.accounts ?? []).some((account) => account.provider === source?.id)
  );
}

/** Every agent's row, in the runtime's order. `found` is `agent_rows`'
 * answer, null until it arrives. */
export function agentItems(
  snapshot: Snapshot,
  found: AgentRow[] | null,
): AgentItem[] {
  const clients = snapshot.clients ?? [];
  const order = [...new Set(clients.map((client) => client.agent))];
  const ids = found?.length ? found.map((row) => row.id) : order;
  return ids.map((id) => {
    const rows = clients.filter((client) => client.agent === id);
    const source = snapshot.providers.find((provider) => provider.id === id);
    const row =
      found?.find((one) => one.id === id) ??
      fallback(id, rows, source?.name ?? rows[0]?.name ?? id);
    const here =
      row.clients.some((client) => client.here) ||
      rows.some((client) => client.detected);
    const standing: Standing =
      row.talks && here
        ? "talks"
        : here || quotaRead(snapshot, source)
          ? "readOnly"
          : "missing";
    return {
      id,
      name: source?.name ?? row.name,
      group: row.group,
      groupName: row.groupName,
      clients: row.clients.map((client) => ({
        ...client,
        row: rows.find((one) => one.id === client.id),
      })),
      rows,
      // With no client listed, the agent's own switch.
      enabled: rows.length
        ? rows.some((client) => client.enabled)
        : (source?.enabled ?? false),
      standing,
      cliFirst: row.smart === "cli",
      turnEndOnly: standing === "talks" && !row.wakes,
      abilities: row.abilities,
      acpOff:
        row.acp && !row.acp.ready ? (row.acp.helper ?? row.acp.server) : null,
      source,
    };
  });
}

/** The `set_provider` calls that turn an agent's row on or off: one for
 * each of its clients, so none is left showing the other state. */
export function enableCalls(
  item: Pick<AgentItem, "id" | "rows">,
  enabled: boolean,
): { id: string; enabled: boolean }[] {
  const ids = item.rows.length ? item.rows.map((row) => row.id) : [item.id];
  return ids.map((id) => ({ id, enabled }));
}

/** The first account's windows of an agent, at most two, as its row
 * shows them: each window's short name and the share used. */
export function quotaLine(quotas: Quota[], now = Date.now()): string | null {
  const first = quotas[0];
  if (!first) return null;
  const account = first.accountId ?? first.account;
  const shown = quotas
    .filter((quota) => (quota.accountId ?? quota.account) === account)
    .filter((quota) => quota.usedPercent !== null)
    .filter((quota) => quota.status !== "stale")
    .filter((quota) => {
      const reset = quota.resetAt ? Date.parse(quota.resetAt) : NaN;
      return !Number.isFinite(reset) || reset > now;
    })
    .slice(0, 2);
  if (!shown.length) return null;
  return shown
    .map(
      (quota) =>
        `${quota.shortLabel ?? quota.name} ${Math.round(quota.usedPercent ?? 0)}%`,
    )
    .join(" · ");
}

/** What needs the person, most pressing first: each names an agent and,
 * where it is about one, the client. */
export type Issue =
  | { kind: "hooks"; agent: string; text: string; hooks: string[] }
  | { kind: "acp"; agent: string; text: string }
  | {
      kind: "missing" | "absent" | "path" | "old" | "signedOut";
      agent: string;
      client: AgentClient;
    };

/** The issues of the agents that are on. A program that is not found is one
 * only where the person turned on a route that runs it, or set a path where
 * nothing can be run: a client that is simply not installed is no issue. */
export function agentIssues(
  items: AgentItem[],
  hookStep: (agent: string) => {
    text: string;
    waiting: boolean;
    hooks: string[];
  } | null,
): Issue[] {
  const issues: Issue[] = [];
  for (const item of items.filter((one) => one.enabled)) {
    const step = hookStep(item.id);
    if (step?.waiting)
      issues.push({
        kind: "hooks",
        agent: item.id,
        text: step.text,
        hooks: step.hooks,
      });
    const routes = item.source?.route;
    const agy = (routes?.onAll ?? [routes?.on]).includes("agy");
    const before = issues.length;
    for (const client of item.clients) {
      const install = client.install;
      if (!install) continue;
      const old = client.needsVersion || install.problemKind === "oldVersion";
      // Its own account reading says the program is not signed in.
      if (install.problemKind === "signedOut")
        issues.push({ kind: "signedOut", agent: item.id, client });
      else if (old && install.found) {
        // Too old only matters for what the person turned on to use it.
        if (agy) issues.push({ kind: "old", agent: item.id, client });
      } else if (install.written && install.problemKind)
        issues.push({ kind: "path", agent: item.id, client });
      else if (!install.found && client.kind === "cli" && agy)
        issues.push({ kind: "missing", agent: item.id, client });
    }
    // Its server cannot be driven, and nothing above says why: Agent HUD's
    // own helper is what is missing.
    if (agy && item.acpOff && issues.length === before)
      issues.push({ kind: "acp", agent: item.id, text: item.acpOff });
  }
  return issues;
}

/** What an agent's own page shows above everything: its issues, and, where
 * nothing of it was found here, each app it could be with the place to set
 * its path. That is no issue on the list, where most agents are simply not
 * installed. */
export function pageIssues(item: AgentItem, issues: Issue[]): Issue[] {
  const own = issues.filter((issue) => issue.agent === item.id);
  if (item.standing !== "missing") return own;
  const absent = item.clients
    .filter((client) => client.pathSettable)
    .filter(
      (client) => !own.some((one) => "client" in one && one.client === client),
    )
    .map((client): Issue => ({ kind: "absent", agent: item.id, client }));
  return [...own, ...absent];
}
