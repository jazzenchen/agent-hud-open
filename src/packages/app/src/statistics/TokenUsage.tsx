import type { Dispatch, SetStateAction } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { useTraePricing, yuan } from "@agent-hud/ui/components/trae-value";
import {
  modelDisclosure,
  referenceCost,
} from "@agent-hud/ui/lib/measured-usage";
import type { FilterChoice, StatisticsResponse } from "@agent-hud/protocol";
import { compact, modelColor, type StatsTheme } from "./StatsTheme";
import { TotalSummary } from "./StatsParts";
import { SectionFilter } from "./SectionFilter";
import { selectionFilter } from "./section-filter";
import { agentChoices, hasMeasured } from "./agent-choices";
import { UsageChart } from "./UsageChart";
import { Bar, ChartPlaceholder } from "./dashboard/Placeholder";

/** The Tokens page's token section: the total, the model and agent filters, and the usage chart. */
export function TokenUsage({
  data,
  loading,
  selectedModels,
  setModels,
  selectedProviders,
  setProviders,
  localAgents = [],
  theme,
  light,
  chartHeight,
}: {
  data: StatisticsResponse | null;
  loading: boolean;
  selectedModels: string[] | null;
  setModels: Dispatch<SetStateAction<string[] | null>>;
  selectedProviders: string[] | null;
  setProviders: Dispatch<SetStateAction<string[] | null>>;
  /** Agents this machine has sessions for that the ledger has not measured yet
   * (TRAE CN today, like other hook-only clients): offered beside Core's, so
   * their sessions can be looked at without borrowing another agent's figures. */
  localAgents?: FilterChoice[];
  theme: StatsTheme;
  light: boolean;
  /** The chart's height, points, where it fills a taller card. */
  chartHeight?: number;
}) {
  const t = useT();
  const { reference } = useTraePricing();
  const available = data?.available;
  const comparison =
    data?.query.providers?.length === 1 &&
    data.query.providers[0] === "trae-cn" &&
    data.totals.selectedTokens > 0 &&
    (!data.totals.cost?.pricedTokens || data.totals.cost.unpricedTokens)
      ? t("API reference") +
        " ≈" +
        yuan(referenceCost(data.totals.tokens, reference))
      : undefined;
  // `available.providers` says who can be offered, not who was measured: Core
  // lists an agent there even when this answer measured nothing of it. The
  // answered rows are the measurement.
  const rows = data?.providers ?? [];
  const measured = rows.map((provider) => ({
    id: provider.id,
    name: provider.name,
  }));
  // A selection with no measured row here has no total to draw: it says so
  // instead of showing a zero, or someone else's usage.
  const unmeasured =
    selectedProviders !== null &&
    !hasMeasured(
      selectedProviders,
      rows.map((provider) => provider.id),
    );
  const providerChoices = agentChoices(measured, localAgents);
  const modelChoices = available?.models ?? [];
  const filter = (
    <SectionFilter
      agents={providerChoices}
      models={modelChoices.map((model) => {
        const value = data?.models.find((entry) => entry.id === model.id);
        // An undisclosed "Auto" reading and an unnamed call are offered under
        // the same words the list uses, never as a model of their own.
        const disclosure =
          model.provider === "trae-cn"
            ? modelDisclosure(model.name || model.id)
            : "named";
        return {
          id: model.id,
          name:
            disclosure === "auto"
              ? t("Auto (undisclosed route)")
              : disclosure === "unknown"
                ? t("Unknown")
                : model.name,
          agent: model.provider,
          color: modelColor(model.id),
          figure: value ? compact(value.selectedTokens) : "—",
        };
      })}
      state={selectionFilter(
        selectedProviders,
        setProviders,
        providerChoices.map((provider) => provider.id),
        selectedModels,
        setModels,
        modelChoices.map((model) => model.id),
      )}
      loading={loading}
      theme={theme}
      light={light}
    />
  );
  return (
    <div
      className="statistics-consumption"
      style={{ padding: "6px 16px 8px", minWidth: 0 }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "flex-start",
          justifyContent: "space-between",
          gap: 12,
          marginBottom: 2,
        }}
      >
        <div style={{ display: "grid", gap: 4, minWidth: 0, paddingTop: 2 }}>
          <strong style={{ fontSize: 13, fontWeight: 600 }}>
            {t("Tokens")}
          </strong>
          {filter}
        </div>
        {data && !unmeasured ? (
          <TotalSummary
            comparison={comparison}
            value={data.totals}
            coverage={data.coverage}
            theme={theme}
          />
        ) : data ? (
          <span style={{ fontSize: 12, color: theme.secondary }}>
            {t("No recorded usage")}
          </span>
        ) : (
          <Bar width={72} height={20} theme={theme} />
        )}
      </div>
      {data && !unmeasured ? (
        <UsageChart data={data} theme={theme} height={chartHeight} />
      ) : (
        <div style={{ paddingTop: 12 }}>
          <ChartPlaceholder height={chartHeight ?? 100} theme={theme} />
        </div>
      )}
    </div>
  );
}
