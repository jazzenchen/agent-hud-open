import { useTraePricing, yuan } from "@agent-hud/ui/components/trae-value";
import {
  referenceCost,
  paybackMultiple,
} from "@agent-hud/ui/lib/measured-usage";
import type { StatisticsProvider } from "@agent-hud/protocol";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { HUDArtwork as HUDLogo } from "@agent-hud/hud/HUDArtwork";
import { listCost, moneyShort } from "@agent-hud/ui/format";
import {
  planMonthlyPrice,
  planValueLabels,
} from "@agent-hud/ui/lib/plan-value";
import type {
  BillingAccount,
  PlanValueResponse,
  StatisticsPlanUse,
} from "@agent-hud/protocol";
import { vendorKey } from "@agent-hud/hud/model";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { number, row, truncate, type StatsTheme } from "../StatsTheme";
import { adviceText } from "../plan-value-text";
import { planPriceForDays } from "./model";
import { Panel } from "./Panel";
import type { Pending } from "./pending";
import { Tween } from "../motion";
import { Bar } from "./Placeholder";

/** Each signed-in plan: its monthly price, what its calls on this Mac over
 * the last 30 days were worth at API list prices, and the multiple. */
export function PlanList({
  trae,
  traePlan,
  data,
  agents,
  balances,
  names,
  range,
  highlighted,
  pending,
  theme,
  light,
}: {
  trae?: StatisticsProvider;
  traePlan?: string | null;
  data: PlanValueResponse | null;
  agents: string[] | null;
  /** API balances, beside the plans as what is left to spend. */
  balances: BillingAccount[];
  /** Agents' names by id, for the balances. */
  names: Map<string, string>;
  /** The page's range: what each plan's calls in it were worth, its days,
   * and how to say it ("in the last 7 days"). */
  range: { use: StatisticsPlanUse[]; days: number; words: string } | null;
  /** The vendor another window asked for, ringed for a moment. */
  highlighted: string | null;
  /** The range's answer, while a filter change waits for it. */
  pending: Pending;
  theme: StatsTheme;
  light: boolean;
}) {
  const t = useT();
  const { language } = useFormat();
  const tile = {
    display: "grid",
    alignContent: "start",
    gap: 4,
    minWidth: 0,
    padding: "10px 12px",
    borderRadius: 8,
    border: `1px solid ${theme.divider}`,
  } as const;
  // A local CNY comparison is kept separate from the API balance tiles.
  const { plan, monthly, reference } = useTraePricing(traePlan);
  const compare =
    trae && (!agents || agents.includes("trae-cn")) && plan && monthly != null;
  const equivalent = trae
    ? trae.cost?.amounts?.CNY != null && !trae.cost.unpricedTokens
      ? trae.cost.amounts.CNY
      : referenceCost(trae.tokens, reference)
    : null;
  const multiple = paybackMultiple(equivalent, monthly, {
    days: Math.max(1, range?.days ?? 30),
  });
  const accounts = (data?.accounts ?? [])
    .filter((a) => !(compare && a.provider === "trae-cn"))
    .filter(
      (account) =>
        !agents ||
        agents.includes(account.provider) ||
        range?.use.some((use) => use.provider === account.provider),
    );
  return (
    <Panel
      area="plans"
      pending={[pending]}
      theme={theme}
      title={t("Subscriptions and balances")}
      meta={t(
        "Each plan's worth at API list prices {{range}}, against its price for those days; what each API balance has left",
        {
          range: range?.words ?? t("in the last {{days}} days", { days: 30 }),
        },
      )}
      actions={
        isTauri() ? (
          <button
            type="button"
            onClick={() => void invoke("hud_show_main", { page: "prices" })}
            style={{
              background: "none",
              border: "none",
              padding: 0,
              font: "inherit",
              fontSize: 11,
              color: theme.secondary,
              cursor: "pointer",
              whiteSpace: "nowrap",
            }}
          >
            {t("Edit price")}
          </button>
        ) : undefined
      }
    >
      {data && !compare && !accounts.length && !balances.length && (
        <span style={{ fontSize: 12, color: theme.secondary }}>
          {t("No signed-in plan for this agent")}
        </span>
      )}
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(auto-fill,minmax(210px,1fr))",
          gap: 12,
        }}
      >
        {!data &&
          [0, 1, 2, 3].map((index) => (
            <div key={index} style={{ ...tile, gap: 8 }}>
              <Bar width="60%" height={12} theme={theme} />
              <Bar width="80%" height={9} theme={theme} />
            </div>
          ))}
        {compare && equivalent != null && multiple != null && (
          <div style={tile}>
            <div style={{ ...row, justifyContent: "space-between", gap: 10 }}>
              <span style={{ ...row, gap: 7, fontWeight: 600, fontSize: 13 }}>
                <HUDLogo source="trae-cn" size={15} light={light} />
                TRAE CN · {plan.name}
              </span>
              <span style={{ ...number, fontSize: 17, fontWeight: 600 }}>
                {multiple > 0 && multiple < 0.005
                  ? "<0.01"
                  : multiple.toFixed(2)}
                ×
              </span>
            </div>
            <span style={{ fontSize: 11, color: theme.secondary }}>
              {yuan(monthly)} / {t("31 days")} · {t("Estimated API value")} ≈
              {yuan(equivalent)}
            </span>
          </div>
        )}
        {accounts.map((account) => {
          const labels = planValueLabels(account, language);
          const use = range?.use.find(
            (entry) => entry.provider === account.provider,
          );
          const effective = planMonthlyPrice(account);
          const currency = effective?.currency ?? "USD";
          const useInCurrency = !use
            ? undefined
            : use.tokens === 0
              ? 0
              : use.amounts && currency in use.amounts
                ? use.amounts[currency]
                : currency === "USD" &&
                    !(use.amounts && Object.keys(use.amounts).length > 0)
                  ? use.usd
                  : undefined;
          // An agent with one plan is valued over the page's range, its
          // price for as many days; otherwise over the plan's last 30 days.
          const own =
            range &&
            effective &&
            effective.amount > 0 &&
            useInCurrency !== undefined &&
            accounts.filter((other) => other.provider === account.provider)
              .length === 1
              ? useInCurrency
              : null;
          const partial =
            own !== null
              ? Boolean(
                  use?.tokens &&
                  (use.partialByCurrency && currency in use.partialByCurrency
                    ? use.partialByCurrency[currency]
                    : use.partial),
                )
              : account.partial;
          const ratio =
            own !== null && effective && effective.amount > 0
              ? own / planPriceForDays(effective.amount, range!.days)
              : account.ratio;
          const worth =
            own !== null
              ? `${moneyShort(own, currency, language)} ${range!.words}`
              : account.value
                ? listCost(account.value.amounts, language) || "—"
                : null;
          return (
            <div key={account.id} className="stats-reveal" style={tile}>
              <div style={{ ...row, justifyContent: "space-between", gap: 10 }}>
                <span style={{ ...row, gap: 7, minWidth: 0 }}>
                  <HUDLogo source={account.provider} size={15} light={light} />
                  <span
                    style={{
                      ...truncate,
                      fontSize: 13,
                      fontWeight: 600,
                      flexShrink: labels.subtitle ? 0 : 1,
                    }}
                  >
                    {labels.title}
                  </span>
                  {labels.subtitle && (
                    <span
                      style={{
                        ...truncate,
                        fontSize: 11,
                        color: theme.secondary,
                      }}
                    >
                      {labels.subtitle}
                    </span>
                  )}
                </span>
                <span style={{ ...number, fontSize: 17, fontWeight: 600 }}>
                  {ratio == null ? (
                    "—"
                  ) : (
                    <Tween
                      value={ratio}
                      format={(value) =>
                        `${partial ? "≥" : ""}${value >= 10 ? Math.round(value) : value.toFixed(1)}×`
                      }
                    />
                  )}
                </span>
              </div>
              <span
                style={{
                  fontVariantNumeric: "tabular-nums",
                  fontSize: 11,
                  color: theme.secondary,
                  overflowWrap: "anywhere",
                }}
              >
                {labels.price}
                {worth
                  ? t(" · worth {{worth}}", { worth })
                  : account.unavailable
                    ? ` · ${account.unavailable}`
                    : ""}
              </span>
              {account.advice && (
                <span
                  style={{
                    fontSize: 11,
                    color: theme.secondary,
                    lineHeight: 1.4,
                  }}
                >
                  {adviceText(account.advice, language)}
                </span>
              )}
            </div>
          );
        })}
        {balances.map((balance) => (
          <div
            key={balance.id}
            id={`api-${vendorKey(balance.vendor)}`}
            style={{
              ...tile,
              boxShadow:
                highlighted === vendorKey(balance.vendor)
                  ? `0 0 0 2px ${theme.secondary}`
                  : "none",
            }}
          >
            <div style={{ ...row, justifyContent: "space-between", gap: 10 }}>
              <span style={{ ...row, gap: 7, minWidth: 0 }}>
                <HUDLogo source={balance.vendor} size={15} light={light} />
                <span style={{ fontSize: 13, fontWeight: 600, flex: "none" }}>
                  {names.get(balance.vendor) ?? balance.label}
                </span>
                <span style={{ fontSize: 11, color: theme.secondary }}>
                  {t("API balance")}
                </span>
              </span>
              <span style={{ ...number, fontSize: 17, fontWeight: 600 }}>
                {moneyShort(balance.amount, balance.currency, language)}
              </span>
            </div>
            <span style={{ fontSize: 11, color: theme.secondary }}>
              {balance.notice ??
                (balance.level === "critical"
                  ? t("Used up")
                  : balance.level === "warning"
                    ? t("Running low [balance]")
                    : t("Prepaid, spent per call"))}
            </span>
          </div>
        ))}
      </div>
      {data && (
        <span style={{ fontSize: 10, color: theme.tertiary }}>
          {t(
            "Monthly list prices checked {{date}}. Calls through a relay or a coding plan are left out.",
            { date: data.checked },
          )}
        </span>
      )}
    </Panel>
  );
}
