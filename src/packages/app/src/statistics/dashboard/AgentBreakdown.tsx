import { useTraePricing, yuan } from "@agent-hud/ui/components/trae-value";
import { modelIsAuto, referenceCost } from "@agent-hud/ui/lib/measured-usage";
import { useState } from "react";
import type {
  StatisticsProvider,
  StatisticsResponse,
} from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { compact, plain, type StatsTheme } from "../StatsTheme";
import { costShort } from "../cost-text";
import { agentColor } from "./colors";
import { Donut, LegendRow } from "./Donut";
import { Panel } from "./Panel";
import type { Pending } from "./pending";
import { Tween } from "../motion";

/** Lines the legend names, agents or an agent's models: as many as the
 * donut shows slices one can tell apart. The rest fold into one line. */
const SHOWN = 3;
import { Bar } from "./Placeholder";

/** Where the range's tokens went: a donut of the agents' shares beside a
 * legend with each one's tokens, worth and sessions. Picking an agent shows
 * its models the same way; with an agent filtered, its models show. */
export function AgentBreakdown({
  data,
  agent,
  pending,
  theme,
  light,
}: {
  data: StatisticsResponse | null;
  agent: string | null;
  /** The range's answer, while a filter change waits for it. */
  pending: Pending;
  theme: StatsTheme;
  light: boolean;
}) {
  const t = useT();
  const { reference } = useTraePricing();
  const { language } = useFormat();
  const [open, setOpen] = useState<string | null>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  const providers = (data?.providers ?? []).filter(
    (provider) => provider.selectedTokens > 0,
  );
  const opened: StatisticsProvider | undefined = providers.find(
    (provider) => provider.id === (agent ?? open),
  );
  const total = Math.max(1, data?.totals.selectedTokens ?? 0);
  const sessions = (count: number | undefined) =>
    count === undefined ? "" : ` · ${t("{{count}} sessions", { count })}`;
  // TRAE CN shares the token chart's model colours. Other agents retain
  // their original tints, largest first.
  const ground = light ? "#fff" : "#2e2e2e";
  const usedModels = opened
    ? opened.models.filter((model) => model.selectedTokens > 0)
    : [];
  const models = opened
    ? usedModels.slice(0, 6).map((model, index) => ({
        id: model.id,
        name:
          opened.id === "trae-cn" && modelIsAuto(model.name)
            ? t("Auto (undisclosed route)")
            : model.name,
        value: model.selectedTokens,
        color:
          opened.id === "trae-cn"
            ? theme.modelColor(model.id)
            : `color-mix(in srgb, ${agentColor(opened.id)} ${100 - index * 15}%, ${ground})`,
        detail:
          opened.id === "trae-cn"
            ? [
                opened.turnMeter?.models?.[model.id]
                  ? t("{{n}} turns", { n: opened.turnMeter.models[model.id] })
                  : null,
                model.cost?.pricedTokens && !model.cost.unpricedTokens
                  ? t("API reference") + " ≈" + costShort(model.cost, language)
                  : t("API reference") +
                    " ≈" +
                    yuan(referenceCost(model.tokens, reference)),
              ]
                .filter(Boolean)
                .join(" · ")
            : costShort(model.cost, language),
      }))
    : [];
  const parts = opened
    ? models
    : providers.map((provider) => ({
        id: provider.id,
        value: provider.selectedTokens,
        color: agentColor(provider.id),
      }));
  const whole = opened ? Math.max(1, opened.selectedTokens) : total;
  // The agents or models past the legend's last line: how many, and what
  // they add up to, at least 1%.
  const listed = opened
    ? usedModels.map((model) => model.selectedTokens)
    : providers.map((provider) => provider.selectedTokens);
  const hidden = listed.length - SHOWN;
  const rest = Math.max(
    1,
    Math.round(
      (listed.slice(SHOWN).reduce((sum, value) => sum + value, 0) / whole) *
        100,
    ),
  );
  return (
    <Panel
      area="agents"
      pending={[pending]}
      theme={theme}
      style={{ gridTemplateRows: "auto 1fr", alignContent: "stretch" }}
      title={opened ? `${opened.name} · ${t("models")}` : t("Share by agent")}
      meta={
        opened
          ? t("Share of its tokens")
          : t("Share of tokens · click an agent for its models")
      }
      actions={
        opened && !agent ? (
          <button
            type="button"
            onClick={() => setOpen(null)}
            style={{ ...plain, fontSize: 11, color: theme.secondary }}
          >
            {t("All agents")}
          </button>
        ) : undefined
      }
    >
      {!data ? (
        <div className="stats-donut-layout">
          <Bar
            width={132}
            height={132}
            radius={66}
            theme={theme}
            style={{
              background: "transparent",
              border: `18px solid ${theme.track}`,
              boxSizing: "border-box",
              maxWidth: "100%",
              height: "auto",
              aspectRatio: "1",
            }}
          />
          <div style={{ display: "grid", gap: 14 }}>
            {[0, 1, 2, 3].map((index) => (
              <div key={index} style={{ display: "grid", gap: 5 }}>
                <Bar width="70%" height={11} theme={theme} />
                <Bar width="45%" height={9} theme={theme} />
              </div>
            ))}
          </div>
        </div>
      ) : !providers.length ? (
        <span style={{ fontSize: 12, color: theme.secondary }}>
          {t("No usage in this range")}
        </span>
      ) : (
        <div className="stats-donut-layout stats-reveal">
          <Donut
            parts={parts}
            total={whole}
            hovered={hovered}
            setHovered={setHovered}
            center={
              <Tween
                value={
                  opened
                    ? opened.selectedTokens
                    : (data?.totals.selectedTokens ?? 0)
                }
                format={(value) => compact(Math.round(value))}
              />
            }
            caption={
              opened?.id === "trae-cn" &&
              opened.turnMeter &&
              opened.turnMeter.turns > 0
                ? t("{{n}} turns", { n: opened.turnMeter.turns })
                : costShort(
                    opened ? opened.cost : (data?.totals.cost ?? null),
                    language,
                  )
            }
            theme={theme}
          />
          <div
            style={{
              display: "grid",
              gap: 2,
              alignContent: "start",
              minWidth: 0,
            }}
          >
            {opened
              ? models
                  .slice(0, SHOWN)
                  .map((model) => (
                    <LegendRow
                      key={model.id}
                      id={model.id}
                      name={model.name}
                      color={model.color}
                      share={model.value / whole}
                      value={
                        <Tween
                          value={model.value}
                          format={(value) => compact(Math.round(value))}
                        />
                      }
                      detail={model.detail}
                      logo={false}
                      hovered={hovered}
                      setHovered={setHovered}
                      theme={theme}
                      light={light}
                    />
                  ))
              : providers
                  .slice(0, SHOWN)
                  .map((provider) => (
                    <LegendRow
                      key={provider.id}
                      id={provider.id}
                      name={provider.name}
                      color={agentColor(provider.id)}
                      share={provider.selectedTokens / total}
                      value={
                        <Tween
                          value={provider.selectedTokens}
                          format={(value) => compact(Math.round(value))}
                        />
                      }
                      detail={`${costShort(provider.cost, language)}${sessions(provider.sessionCount)}`}
                      logo
                      hovered={hovered}
                      setHovered={setHovered}
                      onClick={() => setOpen(provider.id)}
                      theme={theme}
                      light={light}
                    />
                  ))}
            {hidden > 0 && (
              <span
                style={{
                  fontSize: 11,
                  color: theme.secondary,
                  padding: "2px 6px 0 24px",
                }}
              >
                {t("{{agents}} more, {{share}}% together", {
                  agents: hidden,
                  share: rest,
                })}
              </span>
            )}
          </div>
        </div>
      )}
    </Panel>
  );
}
