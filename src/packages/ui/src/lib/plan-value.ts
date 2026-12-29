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

/** A reading like agy /usage names no tier. A reported tier may itself
 * have no published price, and only a known free tier is free. */
export function planValueLabels(
  account: Pick<PlanValueAccount, "name" | "plan" | "planLabel" | "free">,
  language: Language,
) {
  const t = translator(language);
  const tier = account.plan?.name ?? account.planLabel;
  const price = account.plan
    ? t("{{price}}/mo", {
        price: listPrice(account.plan.monthlyUSD, "USD", language),
      })
    : account.free
      ? t("Free")
      : tier
        ? t("No monthly list price")
        : t("Plan not reported");
  return {
    title: tier ?? account.name,
    subtitle: tier ? account.name : null,
    price,
  };
}
