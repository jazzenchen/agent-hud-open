import type { BillingAccount, PanelBlockLayout } from "@agent-hud/protocol";
import {
  dateFormat,
  locale,
  moneyAmount,
  moneyCompact,
  translator,
  type Language,
} from "@agent-hud/ui/format";

/** A balance ID includes the account and currency, unlike accountId. */
export function visibleBalances(
  rows: readonly BillingAccount[],
  layout: PanelBlockLayout = {},
): BillingAccount[] {
  const order = layout.rows ?? [];
  const position = (id: string) => {
    const index = order.indexOf(id);
    return index < 0 ? Infinity : index;
  };
  return rows
    .filter(
      (row) =>
        !(layout.hiddenRows ?? []).includes(row.id) &&
        !(layout.hiddenAccounts ?? []).includes(row.accountId ?? row.id) &&
        (!layout.accounts?.length ||
          layout.accounts.includes(row.accountId ?? row.id)),
    )
    .sort((a, b) => position(a.id) - position(b.id));
}

/** Whether any of these balances knows what the last 24 hours cost. When
 * none does, as when the agent's calls go to an API of its own, its card
 * shows the agent's own last 24 hours instead (#295). */
export function knowsDayCost(rows: readonly BillingAccount[]): boolean {
  return rows.some((row) => row.metrics?.periods.day?.cost != null);
}

/** An unlinked relay can have a period for every range, all empty. */
export function hasBalanceMetrics(account: BillingAccount): boolean {
  return (
    account.currency.toLowerCase() !== "credits" &&
    Object.values(account.metrics?.periods ?? {}).some(
      (row) =>
        row.cost ||
        row.burnRate ||
        row.replyRate ||
        row.series.some((point) => point.amount != null),
    )
  );
}

/** What a balance card can show, in picker order. */
export const balanceMeasures = ["quota", "burn", "cost"] as const;
export type BalanceMeasure = (typeof balanceMeasures)[number];

export function balanceColumns(
  account: BillingAccount,
  period: "day" | "week" | "month",
  selected: BalanceMeasure,
  language: Language,
): { name: string; value: string }[] {
  const measured = hasBalanceMetrics(account);
  const metrics = account.metrics?.periods[period];
  const cost = metrics?.cost;
  const burn = metrics?.burnRate;
  const money = (amount: number, currency: string) =>
    moneyAmount(amount, currency, language);
  const t = translator(language);
  if (measured && selected === "burn") {
    return [
      {
        name: t("Consumption / day"),
        value: burn ? `${money(burn.perDay, burn.currency)}/d` : "—",
      },
      {
        name: t("Estimated depletion"),
        value: metrics?.runsOutAt
          ? dateFormat(locale(language)).format(new Date(metrics.runsOutAt))
          : "—",
      },
    ];
  }
  if (measured && selected === "cost") {
    return [
      {
        name: t("Estimated cost"),
        value: cost ? money(cost.amount, cost.currency) : "—",
      },
      {
        name: t("Output speed"),
        value: metrics?.replyRate
          ? `${metrics.replyRate.lowerBound ? "≥" : ""}${metrics.replyRate.tokensPerSecond.toFixed(1)} tok/s`
          : "—",
      },
    ];
  }
  if (account.planCredits != null && account.rewardCredits != null) {
    return [
      {
        name: account.label || t("Available credits"),
        value: money(account.amount, account.currency),
      },
      {
        name: t("Plan credits"),
        value: money(account.planCredits, account.currency),
      },
      {
        name: t("Reward credits"),
        value: money(account.rewardCredits, account.currency),
      },
    ];
  }
  const balance = {
    name:
      account.label ||
      (account.currency.toLowerCase() === "credits"
        ? t("Available credits")
        : t("Balance")),
    value: money(account.amount, account.currency),
  };
  if (!measured) return [balance];
  return [
    balance,
    {
      name: t("Estimated cost"),
      value: cost ? money(cost.amount, cost.currency) : "—",
    },
  ];
}

/** Balances in their currencies, " · " between them; `compact` for the dock (`moneyCompact`). */
export function balanceText(
  rows: readonly { amount: number | string; currency: string }[],
  language: Language,
  compact = false,
): string | null {
  const format = compact ? moneyCompact : moneyAmount;
  return rows.length
    ? rows.map((b) => format(b.amount, b.currency, language)).join(" · ")
    : null;
}

/** An agent billed by balance alone takes its balances' worst level. */
export function balanceLevel(
  rows: readonly BillingAccount[],
): "normal" | "warning" | "critical" | "stale" | undefined {
  if (!rows.length) return undefined;
  if (rows.some((row) => row.level === "critical")) return "critical";
  if (rows.some((row) => row.level === "warning")) return "warning";
  if (rows.some((row) => row.level === "normal")) return "normal";
  return "stale";
}
