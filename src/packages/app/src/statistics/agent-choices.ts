// The Usage page's agent filters: the ledger lists only the agents it measured
// (`year.providers`, `available.providers`), so an agent whose usage it has not
// measured yet is missing from both the top strip and the section filter.
// `available.providers` also lists candidates the answer measured nothing of,
// so it only names and proposes; these helpers add the agents this machine
// really has sessions for, by their own id, without merging two agents into
// one, and a client that starts reporting usage simply appears as measured.
import type { FilterChoice } from "@agent-hud/protocol";

/** Ids are Core's own: `trae` and `trae-cn` are two agents, and only case and
 * surrounding space are ignored. */
export const agentKey = (value: string) => value.trim().toLowerCase();

/** The measured choices first, then every local agent the list lacks. An
 * agent both name keeps the measured spelling. */
export function agentChoices(
  measured: readonly FilterChoice[],
  local: readonly FilterChoice[],
): FilterChoice[] {
  const choices = new Map<string, FilterChoice>();
  for (const choice of measured) choices.set(agentKey(choice.id), choice);
  for (const choice of local) {
    const key = agentKey(choice.id);
    if (!choices.has(key)) choices.set(key, choice);
  }
  return [...choices.values()];
}

/** The agents this machine has sessions for that the ledger's ids lack: each
 * under its provider's id and name where a provider shares that exact id, else
 * under the session's own source. Two sources stay two agents. */
export function localAgentChoices(
  sessions: readonly { source: string }[],
  providers: readonly { id: string; name: string }[],
  measuredIds: readonly string[],
  nameOf: (source: string) => string,
): FilterChoice[] {
  const known = new Set(measuredIds.map(agentKey));
  const choices = new Map<string, FilterChoice>();
  for (const session of sessions) {
    const key = agentKey(session.source);
    if (known.has(key) || choices.has(key)) continue;
    const provider = providers.find((entry) => agentKey(entry.id) === key);
    choices.set(key, {
      id: provider?.id ?? session.source,
      name: provider?.name ?? nameOf(session.source),
    });
  }
  return [...choices.values()];
}

/** Whether a selection holds an agent the ledger measured. Null asks for every
 * agent, which the ledger answers with what it has. A selection of agents it
 * never measured has nothing to total: its figure is unknown, not zero, and
 * never another agent's usage. */
export function hasMeasured(
  selected: readonly string[] | null,
  measuredIds: readonly string[],
): boolean {
  if (selected === null) return true;
  const keys = new Set(measuredIds.map(agentKey));
  return selected.some((id) => keys.has(agentKey(id)));
}
