import type { PanelBlockLayout, Snapshot } from "@agent-hud/protocol";
import { visibleBalances } from "./balance-rows.ts";

/** One API of another vendor that an agent's configuration points at, as
 * the agent's own block says it. */
export interface ApiLine {
  key: string;
  vendor: string;
  name: string;
  /** The account's own block is on show: a line that names it, and no
   * figure a second time. */
  see: boolean;
  balance: { amount: number; currency: string } | null;
}

/** The APIs of other vendors `agent` spends, for its block in a panel whose
 * API blocks are `shown` (a vendor to its block's layout; absent when that
 * vendor's block is not on show). An API whose account has a row on show
 * there is named; any other shows its balance here. */
export function apiLines(
  snapshot: Snapshot,
  agent: string,
  shown: ReadonlyMap<string, PanelBlockLayout | undefined>,
): ApiLine[] {
  const provider = snapshot.providers.find((one) => one.id === agent);
  return (provider?.thirdPartyApis ?? []).flatMap((api) => {
    const vendor = api.shownUnder;
    if (!vendor || !api.accountId) return [];
    const rows = shown.has(vendor)
      ? visibleBalances(
          snapshot.billing.filter((row) => row.vendor === vendor),
          shown.get(vendor),
        )
      : [];
    const see = rows.some((row) => (row.accountId ?? row.id) === api.accountId);
    if (!see && !api.balance) return [];
    return [
      {
        key: api.id,
        vendor,
        name: api.profile || api.name,
        see,
        balance: api.balance,
      },
    ];
  });
}
