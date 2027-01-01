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

/** Why an agent has nothing read, in the fewest words: its row says only
 * this, and what the reader itself said is under the row. */
export type Unread = "signedOut" | "failed" | "noKey" | "nothing";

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
  /** Why nothing was read; null where something was. A reading that
   * failed counts on the tab (`quotaProblems`). */
  unread: Unread | null;
  /** What the reader said of it, at length, with what to do next. */
  notice: string | null;
}

/** The agents with something to read, those read first, then those not: one
 * with a quota or a balance; one whose reading failed, or that says why it
 * has none; one read in several ways the person chooses between; and one
 * that takes a key though none is saved yet. An agent with nothing to read
 * and nothing to say is not listed. Each group keeps the runtime's order. */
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
    // Keep the sample and its timestamp in details. An expired file is
    // never a green "Ready" or an unqualified percentage in the list.
    const expired = quotas.some(
      (quota) =>
        quota.readFrom?.id === "external-file" &&
        (quota.status === "stale" ||
          (quota.resetAt && Date.parse(quota.resetAt) <= Date.now())),
    );
    const read = (!expired && quotas.length > 0) || billing.length > 0;
    const takesKey = (status?.configurableFields ?? []).length > 0;
    const failed = (expired || status?.status === "error") && source.enabled;
    const unread: Unread | null = read
      ? null
      : failed
        ? status?.failure === "signedOut"
          ? "signedOut"
          : "failed"
        : takesKey && !status?.configured
          ? "noKey"
          : status?.notice ||
              status?.quotaSources ||
              (status?.webSignIn?.provider === "workbuddy-intl" &&
                status.webSignIn.sites.length > 0) ||
              takesKey ||
              (source.enabled && source.detected && source.quotaPace?.length)
            ? "nothing"
            : null;
    if (!read && !unread) continue;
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
      windows: expired ? null : quotaLine(quotas),
      unread,
      // A reading that went through may carry a notice too: said under the
      // row, never on it.
      notice: status?.notice ?? null,
    });
  }
  return [
    ...items.filter((item) => !item.unread),
    ...items.filter((item) => item.unread),
  ];
}

/** How many agents' quotas could not be read: the number on the tab. An
 * agent with no key saved yet waits for nothing. */
export function quotaProblems(items: QuotaItem[]) {
  return items.filter(
    (item) => item.unread === "signedOut" || item.unread === "failed",
  ).length;
}
