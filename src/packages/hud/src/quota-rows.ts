import type { PanelBlockLayout, PanelLayout, Quota } from "@agent-hud/protocol";

/** The key a layout writes for a quota row: its account-free window key when
 * it has one, else the Swift app's window id so layouts carried over from it
 * keep naming the same row, else its id. */
export function quotaRowKey(row: Quota): string {
  return row.windowKey ?? row.legacyWindowId ?? row.id;
}

/** Whether a layout key names this row: its id, its account-free window key,
 * its Swift window id, or that window id without the account (one key for
 * every account's row). A row that stands for several accounts (`merged`) is
 * named by any key that names one of theirs (`parts`), so a layout made while
 * they showed apart still orders and hides it (panel_rows.rs `row_matches`). */
export function quotaRowMatches(row: Quota, key: string): boolean {
  return named(row, key) || mergedParts(row).some((part) => named(part, key));
}

/** What a layout key is compared with: a row's, or one account's row within a
 * merged row. */
type Keyed = Pick<Quota, "id"> &
  Partial<Pick<Quota, "accountId" | "windowKey" | "legacyWindowId">>;

function named(row: Keyed, key: string): boolean {
  return (
    row.id === key ||
    row.windowKey === key ||
    row.legacyWindowId === key ||
    !!(
      row.accountId &&
      row.legacyWindowId?.startsWith(`${row.accountId}/`) &&
      row.legacyWindowId.slice(row.accountId.length + 1) === key
    )
  );
}

/** The accounts' own rows a merged row stands for; none for any other row. */
function mergedParts(row: Quota): NonNullable<Quota["parts"]> {
  return row.merged ? (row.parts ?? []) : [];
}

/** Whether a layout's hidden rows name this row by any of its keys. */
export function quotaRowHidden(
  row: Quota,
  hiddenRows: readonly string[],
): boolean {
  return hiddenRows.some((key) => quotaRowMatches(row, key));
}

/** Hidden rows after one row is shown again: every key that names it goes, and
 * the other rows such a key hid (a window named without its account) stay
 * hidden under their own keys. */
export function withRowShown(
  hiddenRows: readonly string[],
  row: Quota,
  rows: readonly Quota[],
): string[] {
  const dropped = hiddenRows.filter((key) => quotaRowMatches(row, key));
  const others = rows
    .filter(
      (other) =>
        other.id !== row.id &&
        dropped.some((key) => quotaRowMatches(other, key)),
    )
    .map(quotaRowKey)
    .filter((key) => !quotaRowMatches(row, key));
  return [
    ...new Set([
      ...hiddenRows.filter((key) => !dropped.includes(key)),
      ...others,
    ]),
  ];
}

/** Rows in a layout's order: a row stands where the first key that names it
 * does; rows no key names follow in the order they came. */
export function inRowOrder<T extends Quota>(
  rows: readonly T[],
  order: readonly string[],
): T[] {
  const position = (row: T) => {
    const index = order.findIndex((key) => quotaRowMatches(row, key));
    return index < 0 ? Infinity : index;
  };
  return [...rows].sort((a, b) => position(a) - position(b));
}

/** Account labels are display values; provider identity owns saved visibility. */
export function quotaAccountKey(row: Quota): string {
  return row.accountId ?? row.account ?? "unassigned";
}

/** A row as a block's accounts leave it: none when its account is hidden, or
 * when the block names accounts and not this one (panel_rows.rs `row_shown`).
 *
 * A merged row is of a named account when any of its accounts is. An account
 * hidden by itself is left out of it: the row then shows the tightest of the
 * accounts that remain, and none when none does. Hiding the merged row (by
 * its own account id) and hiding an account are apart: each stays in the
 * layout as it was. */
export function accountRow<T extends Quota>(
  row: T,
  block: PanelBlockLayout | undefined,
): T | null {
  const hidden = block?.hiddenAccounts ?? [];
  const only = block?.accounts ?? [];
  const parts = mergedParts(row);
  const named =
    !only.length ||
    only.includes(quotaAccountKey(row)) ||
    parts.some((part) => only.includes(part.accountId));
  if (hidden.includes(quotaAccountKey(row)) || !named) return null;
  if (!parts.length) return row;
  const left = parts.filter((part) => !hidden.includes(part.accountId));
  if (!left.length) return null;
  if (left.length === parts.length) return row;
  const first = left[0];
  if (first.accountId === row.tightest) return { ...row, parts: left };
  // The figures of the tightest account that is left; what was measured of
  // the hidden one's window goes with it.
  return {
    ...row,
    parts: left,
    tightest: first.accountId,
    usedPercent: first.usedPercent,
    resetAt: first.resetAt,
    status: first.status ?? row.status,
    account: first.account,
    readFrom: first.readFrom,
    metrics: undefined,
  };
}

/** The rows a block shows, in its order: none its layout hides, none of a
 * hidden account, only the accounts it names when it names some. */
export function blockRows<T extends Quota>(
  rows: readonly T[],
  block: PanelBlockLayout | undefined,
): T[] {
  return inRowOrder(
    rows
      .filter((row) => !quotaRowHidden(row, block?.hiddenRows ?? []))
      .flatMap((row) => accountRow(row, block) ?? []),
    block?.rows ?? [],
  );
}

/** An agent's rows the panel shows, each under its own block's layout
 * (vendors.rs `row_shown`). */
export function shownRows<T extends Quota>(
  rows: readonly T[],
  layout: PanelLayout | undefined,
): T[] {
  return rows.flatMap((row) => blockRows([row], layout?.blocks?.[row.vendor]));
}
