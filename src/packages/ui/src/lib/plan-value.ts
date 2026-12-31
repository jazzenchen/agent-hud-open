import type { PlanValueAccount, Snapshot } from "@agent-hud/protocol";
import { listPrice, translator, type Language } from "../format.ts";

/** A quota reader can identify a plan without any new calls in the ledger. */
export function planValueRevision({
  statisticsRevision = 0,
  accounts = [],
}: Pick<Snapshot, "statisticsRevision" | "accounts">): string {
  return JSON.stringify([
    statisticsRevision,
    accounts.map(({ id, plan }) => [id, plan]),
  ]);
}

/** Older snapshots have only the catalog tier. New snapshots carry the
 * price the owner chose, including an explicit zero. */
type Priced = Pick<PlanValueAccount, "plan" | "monthlyPrice">;

export function planMonthlyPrice({ monthlyPrice, plan }: Priced) {
  return (
    monthlyPrice ??
    (plan
      ? {
          currency: "USD" as const,
          amount: plan.monthlyUSD,
          origin: "catalog" as const,
        }
      : null)
  );
}

/** A reading like agy /usage names no tier. A reported tier may itself
 * have no published price, and only a known free tier is free. */
export function planValueLabels(
  account: Priced & Pick<PlanValueAccount, "name" | "planLabel" | "free">,
  language: Language,
) {
  const t = translator(language);
  const tier = account.plan?.name ?? account.planLabel;
  const monthly = planMonthlyPrice(account);
  const price =
    monthly?.amount === 0 || (!monthly && account.free)
      ? t("Free")
      : monthly
        ? t("{{price}}/mo", {
            price: listPrice(monthly.amount, monthly.currency, language),
          })
        : tier
          ? t("No monthly list price")
          : t("Plan not reported");
  return {
    title: tier ?? account.name,
    subtitle: tier ? account.name : null,
    price,
  };
}
