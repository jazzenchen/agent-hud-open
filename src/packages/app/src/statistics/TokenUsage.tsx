import type { Dispatch, SetStateAction } from "react";
import { useT } from "@agent-hud/ui/format-context";
import type { StatisticsResponse } from "@agent-hud/protocol";
import { compact, modelColor, type StatsTheme } from "./StatsTheme";
import { TotalSummary } from "./StatsParts";
import { SectionFilter } from "./SectionFilter";
import { selectionFilter } from "./section-filter";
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
  theme: StatsTheme;
  light: boolean;
  /** The chart's height, points, where it fills a taller card. */
  chartHeight?: number;
}) {
  const t = useT();
  const available = data?.available;
  const providerChoices = available?.providers ?? [];
  const modelChoices = available?.models ?? [];
  const filter = (
    <SectionFilter
      agents={providerChoices}
      models={modelChoices.map((model) => {
        const value = data?.models.find((entry) => entry.id === model.id);
        return {
          id: model.id,
          name: model.name,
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
        {data ? (
          <TotalSummary
            value={data.totals}
            coverage={data.coverage}
            theme={theme}
          />
        ) : (
          <Bar width={72} height={20} theme={theme} />
        )}
      </div>
      {data ? (
        <UsageChart data={data} theme={theme} height={chartHeight} />
      ) : (
        <div style={{ paddingTop: 12 }}>
          <ChartPlaceholder height={chartHeight ?? 100} theme={theme} />
        </div>
      )}
    </div>
  );
}
