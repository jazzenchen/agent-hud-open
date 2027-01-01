import { moneyShort, percent1 } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import {
  TraeValue,
  useTraePricing,
  yuan,
} from "@agent-hud/ui/components/trae-value";
import {
  referenceCost,
  paybackMultiple,
  TRAE_CN_CYCLE_DAYS,
} from "@agent-hud/ui/lib/measured-usage";
import type { StatisticsResponse } from "@agent-hud/protocol";
import { compact, type StatsTheme } from "../StatsTheme";
import { cacheHit, change, DAY, type PlanReturn } from "./model";
import { useTweens } from "../motion";
import { cacheCounts, meteredCacheHelp } from "../../lib/metered-cache";
import { Figure } from "./FigureTile";
import type { Pending } from "./pending";

/** "↑ 14%", "↓ 3%", "±0%". */
function delta(value: number | null) {
  if (value === null || !Number.isFinite(value)) return null;
  const rounded = Math.round(value * 100);
  if (rounded === 0) return "±0%";
  return `${rounded > 0 ? "↑" : "↓"} ${Math.abs(rounded)}%`;
}

/** The overview's big figures for the range: tokens, their worth at API
 * prices, what the subscriptions returned, sessions and the cache hit rate,
 * each with its trend. */
export function Figures({
  data,
  plan,
  prices,
  compared,
  days,
  agentHasPlan,
  traePlan = null,
  pending,
  theme,
}: {
  data: StatisticsResponse | null;
  plan: PlanReturn | null;
  /** The plans' monthly prices by agent, for the return's trend. */
  prices: Map<string, number>;
  /** "the 7 days before"; null where a comparison would mislead. */
  compared: string | null;
  days: number;
  agentHasPlan: boolean;
  /** The plan TRAE CN reports for its account ("Pro+"), for its own card. */
  traePlan?: string | null;
  /** The range's answer, while a filter change waits for it. */
  pending: Pending;
  theme: StatsTheme;
}) {
  const t = useT();
  const { language } = useFormat();
  const previous = compared ? data?.previous : null;
  const versus = (value: number | null) => {
    const text = delta(value);
    if (!text || !compared) return null;
    return t("{{change}} vs {{compared}}", { change: text, compared });
  };
  const buckets = data?.buckets ?? [];
  const bucketDays = (data?.query.bucketMinutes ?? 1440) / 1440;
  const monthly = [...prices.values()].reduce((sum, price) => sum + price, 0);
  const tokens = data?.totals.selectedTokens ?? null;
  // US dollars, unless everything was priced in another currency.
  const amounts = data?.totals.cost?.amounts ?? {};
  const main =
    amounts.USD > 0
      ? "USD"
      : (Object.keys(amounts).find((code) => amounts[code] > 0) ?? "USD");
  const cost: number | null = amounts[main] ?? null;
  const others = Object.entries(amounts)
    .filter(([code, amount]) => code !== main && amount > 0)
    .map(([code, amount]) => `+${moneyShort(amount, code, language)}`)
    .join(" ");
  const sessions = data?.sessionCount ?? null;
  const hit = data ? cacheHit(data.totals.tokens) : null;
  // The figures move to their new values rather than jump.
  // They decrypt into place when they first arrive, then count.
  const [tokensNow, costNow, ratioNow, sessionsNow, hitNow] = useTweens(
    [tokens ?? 0, cost ?? 0, plan?.ratio ?? 0, sessions ?? 0, hit ?? 0],
    undefined,
    Boolean(data),
  );
  const hitBefore = previous ? cacheHit(previous.tokens) : null;
  const perDay = (value: number) => value / Math.max(1, days);
  const unpriced = (data?.totals.cost?.unpricedTokens ?? 0) > 0;
  const money = (value: number) => moneyShort(value, main, language);
  const daily = (text: string) =>
    days > 1 ? t("≈ {{amount}} a day", { amount: text }) : null;
  // Comparison uses the same interval as the selected provider. Never
  // blend the Auto fallback into the "All agents" monetary totals.
  const {
    reference,
    monthly: price,
    plan: tier,
    custom,
  } = useTraePricing(traePlan);
  const traeOnly =
    data?.query.providers?.length === 1 &&
    data.query.providers[0] === "trae-cn";
  const trae = traeOnly
    ? data.providers.find((p) => p.id === "trae-cn" && p.selectedTokens > 0)
    : undefined;
  const counts = data?.totals.tokens;
  const cacheHelp = traeOnly
    ? meteredCacheHelp(t)
    : t("Cache reads ÷ (new input + cache writes + cache reads)");
  const cacheComparison =
    hit !== null && hitBefore !== null && compared
      ? t("{{change}} pts vs {{compared}}", {
          change: `${hit >= hitBefore ? "↑" : "↓"} ${Math.abs((hit - hitBefore) * 100).toFixed(1)}`,
          compared,
        })
      : null;
  const comparedValue = trae && (unpriced || cost == null);
  const referenceName = custom ? t("Custom rates") : reference.name;
  const equivalent = trae
    ? comparedValue
      ? referenceCost(trae.tokens, reference)
      : (amounts.CNY ?? null)
    : null;
  const intervalDays = Math.max(1, days);
  const multiple = paybackMultiple(equivalent, price, { days: intervalDays });
  const costSeries = buckets.map((b) =>
    comparedValue ? referenceCost(b.tokens, reference) : (b.costCNY ?? 0),
  );
  const basis = comparedValue
    ? t(
        "Comparison at {{model}} rates. Auto does not disclose the routed model.",
        { model: referenceName },
      )
    : t("Every token kind at the vendors' API list prices");
  return (
    <>
      <div className="stats-figures">
        <Figure
          loading={!data}
          label={t("Tokens")}
          value={tokens === null ? "—" : compact(Math.round(tokensNow))}
          line={
            tokens === null
              ? null
              : (versus(change(tokens, previous?.selectedTokens ?? null)) ??
                daily(compact(perDay(tokens))))
          }
          series={buckets.map((bucket) => bucket.selectedTokens)}
          pending={pending}
          theme={theme}
        />
        <Figure
          loading={!data}
          label={
            comparedValue ? t("Estimated API value") : t("Worth at API prices")
          }
          value={
            comparedValue && equivalent != null
              ? "≈" + yuan(equivalent)
              : cost === null
                ? "—"
                : `${money(costNow)}${unpriced ? "+" : ""}`
          }
          suffix={comparedValue ? null : others || null}
          hint={
            comparedValue
              ? basis
              : t("Every token kind at the vendors' API list prices")
          }
          line={
            comparedValue
              ? t("Reference {{model}}", { model: referenceName })
              : cost === null
                ? null
                : (versus(
                    change(cost, previous?.cost?.amounts[main] ?? null),
                  ) ?? daily(money(perDay(cost))))
          }
          series={
            comparedValue
              ? costSeries
              : buckets.map(
                  (bucket) =>
                    (main === "CNY" ? bucket.costCNY : bucket.costUSD) ?? 0,
                )
          }
          pending={pending}
          theme={theme}
        />
        <Figure
          loading={!data}
          label={
            comparedValue
              ? t("Estimated subscription return")
              : t("Subscriptions returned")
          }
          value={
            trae
              ? multiple == null
                ? "—"
                : (multiple > 0 && multiple < 0.005
                    ? "<0.01"
                    : multiple.toFixed(2)) + "×"
              : plan
                ? `${plan.partial ? "≥" : ""}${ratioNow >= 10 ? Math.round(ratioNow) : ratioNow.toFixed(1)}×`
                : "—"
          }
          hint={
            trae
              ? t("Subscription list price, prorated over 31 days") +
                " · " +
                basis
              : t(
                  "What the subscribed agents' calls were worth at API prices, against the plans' monthly prices for the days shown",
                )
          }
          line={
            trae
              ? tier && price != null
                ? t("{{tier}} · {{amount}} for period", {
                    tier: tier.name,
                    amount: yuan((price * intervalDays) / TRAE_CN_CYCLE_DAYS),
                  })
                : t("Choose plan")
              : plan
                ? t("{{value}} on {{price}} of plans", {
                    value: money(plan.value),
                    price: money(plan.price),
                  })
                : data
                  ? agentHasPlan
                    ? t("No usage in this range")
                    : t("No priced plan for this agent")
                  : null
          }
          series={
            trae
              ? costSeries.map((value) =>
                  paybackMultiple(value, price, { days: bucketDays }),
                )
              : buckets.map((_, index) => {
                  if (!monthly) return null;
                  const value = (data?.planUse ?? [])
                    .filter((use) => prices.has(use.provider))
                    .reduce((sum, use) => sum + (use.series[index] ?? 0), 0);
                  return value / ((monthly * bucketDays) / 30);
                })
          }
          pending={pending}
          theme={theme}
        />
        <Figure
          loading={!data}
          label={t("Sessions")}
          value={
            sessions === null ? "—" : Math.round(sessionsNow).toLocaleString()
          }
          hint={t(
            "Sessions that used tokens; a sub-agent counts toward its session",
          )}
          line={
            sessions === null
              ? null
              : (versus(change(sessions, previous?.sessionCount ?? null)) ??
                daily(perDay(sessions).toFixed(1)))
          }
          series={buckets.map((bucket) => bucket.sessions ?? 0)}
          pending={pending}
          theme={theme}
        />
        <Figure
          loading={!data}
          label={traeOnly ? t("Metered cache hit rate") : t("Cache hit rate")}
          value={hit === null ? "—" : percent1(hitNow * 100)}
          hint={
            traeOnly && cacheComparison
              ? cacheHelp + "\n" + cacheComparison
              : cacheHelp
          }
          line={
            traeOnly &&
            (!data.providers.some((p) => p.id === "trae-cn") || !counts)
              ? t("No recorded usage")
              : traeOnly && counts
                ? cacheCounts(counts, compact, t)
                : (cacheComparison ??
                  (data && hit != null
                    ? t("{{tokens}} read from cache", {
                        tokens: compact(data.totals.tokens.cacheRead),
                      })
                    : null))
          }
          series={buckets.map((bucket) => cacheHit(bucket.tokens))}
          pending={pending}
          theme={theme}
        />
      </div>
      {trae && (
        <div
          style={{
            marginTop: 10,
            borderRadius: 10,
            padding: "10px 16px",
            background: theme.card,
            border: "1px solid " + theme.border,
          }}
        >
          <TraeValue
            tokens={trae.tokens}
            meter={trae.turnMeter}
            settings
            planLabel={traePlan}
          />
        </div>
      )}
    </>
  );
}

export const spanDays = (span: { from: number; to: number }) =>
  Math.max(1 / 24, (span.to - span.from) / DAY);
