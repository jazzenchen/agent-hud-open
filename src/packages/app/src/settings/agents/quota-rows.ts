// Settings → Agents → Quota lists every agent whose quota or balance Agent
// HUD reads or could read, whether or not a client of it is installed: a
// subscription's account, a key saved for a plan with no client, a
// balance. Each row says what was read, or why nothing was.
import { vendorKey } from "@agent-hud/hud/model";
import type {
  Account,
  BillingAccount,
  PanelLayout,
  Provider,
  Quota,
  Snapshot,
} from "@agent-hud/protocol";
import { quotaLine } from "./agent-rows";

export interface QuotaItem {
  id: string;
  name: string;
  source: Provider;
  quotas: Quota[];
  billing: BillingAccount[];
  accounts: Account[];
  /** Its block in the panel, as the layout names it; null with nothing
   * read yet. */
  block: string | null;
  /** Whether the panel shows its block. */
  shown: boolean;
  /** Its first account's windows in a line, where it has windows. */
  windows: string | null;
  /** Why nothing could be read, in the reader's own words, with what to
   * do next. */
  problem: string | null;
}

/** The agents with something to read, in the runtime's order: one with a
 * quota, a balance or an account, one whose reading failed, and one that
 * takes credentials though none are saved yet. */
export function quotaItems(snapshot: Snapshot, layout: PanelLayout) {
  const items: QuotaItem[] = [];
  for (const source of snapshot.providers) {
    const same = (vendor: string) => vendorKey(vendor) === vendorKey(source.id);
    const quotas = snapshot.quotas.filter((quota) => same(quota.vendor));
    const billing = snapshot.billing.filter((one) => same(one.vendor));
    const accounts = (snapshot.accounts ?? []).filter((one) =>
      same(one.provider),
    );
    const status = source.accountStatus;
    const failed = status?.status === "error";
    const takesKey = (status?.configurableFields ?? []).length > 0;
    const read = quotas.length + billing.length + accounts.length > 0;
    if (!read && !failed && !takesKey) continue;
    const block =
      quotas[0]?.vendor ?? (billing[0] ? `api:${billing[0].vendor}` : null);
    items.push({
      id: source.id,
      name: source.name,
      source,
      quotas,
      billing,
      accounts,
      block,
      shown: block ? !layout.blocks?.[block]?.hidden : false,
      windows: quotaLine(quotas),
      problem: failed && source.enabled ? (status?.notice ?? null) : null,
    });
  }
  return items;
}

/** How many agents' quotas could not be read: the number on the tab. */
export function quotaProblems(items: QuotaItem[]) {
  return items.filter((item) => item.problem).length;
}
