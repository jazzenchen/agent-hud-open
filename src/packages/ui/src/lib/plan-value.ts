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

/** What the plan's calls were worth as a multiple of what the plan costs.
 * Both figures are taken in the plan's own currency, so a yuan plan is never
 * divided by a dollar value (nor the other way round): Core's `ratio` is a
 * dollar reading, and a plan priced in another currency falls back to the
 * worth recorded in that currency. Null where the price or a worth in it is
 * unknown, which a panel writes "—" for; never zero. */
export function planValueRatio(
  account: Priced & Pick<PlanValueAccount, "ratio" | "value" | "partial">,
): { ratio: number | null; partial: boolean } {
  const monthly = planMonthlyPrice(account);
  const currency = monthly?.currency ?? "USD";
  const priced = account.value?.amounts;
  const worth = priced?.[currency];
  // Worth in the plan's own currency: a like-for-like reading, at least as
  // long as none of the calls was priced elsewhere or left unpriced.
  if (monthly && monthly.amount > 0 && priced && worth != null && worth >= 0) {
    const pricedElsewhere = Object.keys(priced).some(
      (code) => code !== currency,
    );
    return {
      ratio: worth / monthly.amount,
      partial:
        account.partial ||
        pricedElsewhere ||
        (account.value?.unpricedTokens ?? 0) > 0,
    };
  }
  // Nothing worth in the plan's currency: only a dollar plan may use Core's
  // dollar ratio, which prices dollars against dollars.
  if (currency !== "USD") return { ratio: null, partial: account.partial };
  return { ratio: account.ratio, partial: account.partial };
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
