import { useMemo, useState } from "react";
import { vendorKey } from "@agent-hud/hud/model";
import {
  matchesQuotaWindow,
  quotaAccountScope,
} from "@agent-hud/hud/panel/quota-groups";
import type {
  NativeMethod,
  Session,
  Snapshot,
  StatisticsTokenKind,
} from "@agent-hud/protocol";
import { readJSON, storageKeys } from "./lib/storage-keys";
import {
  Coverage,
  IndexingProgress,
  RefreshFailed,
} from "./statistics/StatsParts";
import { dimensionsLabel, freshKinds, themeFor } from "./statistics/StatsTheme";
import { useStatisticsEnd } from "./statistics/use-statistics-end";
import { useProviderHighlight } from "./statistics/use-provider-highlight";
import { quotaRows } from "./statistics/dashboard/QuotaRows";
import { TokenUsage } from "./statistics/TokenUsage";
import { localAgentChoices } from "./statistics/agent-choices";
import { AgentCards } from "./statistics/AgentCards";
import { FilterBar } from "./statistics/dashboard/FilterBar";
import { Figures, spanDays } from "./statistics/dashboard/Figures";
import { ActivityCard } from "./statistics/dashboard/ActivityCard";
import { AgentBreakdown } from "./statistics/dashboard/AgentBreakdown";
import { PlanList } from "./statistics/dashboard/PlanList";
import { rangeText } from "./statistics/dashboard/range-text";
import { usePendingLook } from "./statistics/dashboard/pending";
import { pageStyle } from "./statistics/dashboard/Panel";
import {
  useOverview,
  useQuotaSpan,
  useSavedRange,
} from "./statistics/dashboard/use-overview";
import {
  planPrices,
  planReturn,
  rangeSpan,
} from "./statistics/dashboard/model";
import { snapshotLanguage, systemTimeZone } from "@agent-hud/ui/format";
import { planValueRevision } from "@agent-hud/ui/lib/plan-value";
import { useT } from "@agent-hud/ui/format-context";
import { indexingText } from "@agent-hud/ui/text/indexing";
import { usesMacWords } from "./lib/host-os";

interface StatisticsProps {
  snapshot: Snapshot;
  /** The window's look (App's theme): with Match screen on, the look of the screen the window is on. */
  light: boolean;
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  onSelectSession?: (session: Session) => void;
}

/** The Usage page: filters on top that every section follows, the big
 * figures, every day as a heatmap, the token chart beside each agent's
 * share, the plans and balances, and a card per agent with its quota by
 * day. Its grid re-flows with the window's width. The native window owns
 * the tabs. */
export default function Statistics({
  snapshot,
  light,
  action,
  active = true,
}: StatisticsProps) {
  const [range, setRange] = useSavedRange();
  const [providers, setProviders] = useState<string[] | null>(null);
  const [models, setModels] = useState<string[] | null>(null);
  const [selectedKinds, setKinds] = useState<StatisticsTokenKind[]>(freshKinds);
  const [hiddenAgentCards, setHiddenAgentCards] = useState<string[]>(
    () => (readJSON(storageKeys.hiddenAgentCards) as string[] | null) ?? [],
  );
  const [refresh, setRefresh] = useState(0);
  // generatedAt is a presentation/collector clock, not a ledger invalidation signal.
  const revision = snapshot.statisticsRevision ?? 0;
  const end = useStatisticsEnd(revision, refresh, active);
  const timeZone = useMemo(systemTimeZone, []);
  const language = snapshotLanguage(snapshot);
  const indexing = indexingText(snapshot.indexing, language);
  const t = useT();
  const kindsLabel = dimensionsLabel(selectedKinds, language);
  const span = useMemo(() => rangeSpan(range, end), [range, end]);
  const quotaDays = useQuotaSpan(range, end, snapshot.quotas, active);
  const overview = useOverview({
    action,
    quotaScope: quotaAccountScope(snapshot),
    revision,
    active,
    span,
    end,
    kinds: selectedKinds,
    providers,
    models,
    timeZone,
    planRevision: planValueRevision(snapshot),
    quotaSpan: quotaDays,
    reading: Boolean(snapshot.indexing && !snapshot.indexing.complete),
  });
  const { data, year, error, loading, plans, quota, pending } = overview;
  const catalog = data?.available.models ?? year?.available.models;
  const theme = useMemo(
    () => themeFor(light, language, catalog),
    [light, language, catalog],
  );
  const trendLook = usePendingLook(pending.range);
  const live = useMemo(
    () => new Map(snapshot.quotas.map((entry) => [entry.id, entry])),
    [snapshot.quotas],
  );
  const rows = useMemo(
    () =>
      quotaRows(quota, quotaDays.from, quotaDays.count).filter(
        (entry) =>
          matchesQuotaWindow(entry.window, live) &&
          (!providers ||
            providers.some(
              (id) => vendorKey(id) === vendorKey(entry.window.vendor),
            )),
      ),
    [quota, quotaDays.from, quotaDays.count, providers, live],
  );
  // The strip offers the agents the ledger measured (rows with tokens) and, as
  // candidates, the ones this machine has sessions for that it has not measured
  // yet (TRAE CN today). `available.providers` only says who can be offered —
  // Core lists TRAE CN there even when the answer measured nothing.
  const agents = useMemo(() => {
    const measured = (year?.providers ?? [])
      .filter((provider) => provider.selectedTokens > 0)
      .map((provider) => ({ id: provider.id, name: provider.name }));
    return [
      ...measured,
      ...localAgentChoices(
        snapshot.sessions,
        data?.available?.providers ?? snapshot.providers,
        measured.map((agent) => agent.id),
        (source) => source,
      ),
    ];
  }, [year, data, snapshot.sessions, snapshot.providers]);
  // A selection with no measured row in this answer has no figure: `data`
  // rows are what the range actually measured, by exact id. A zero total is
  // nobody's measurement, and must never turn into everyone else's usage.
  const unmeasured =
    Boolean(providers) &&
    !(data?.providers ?? []).some((provider) =>
      providers!.includes(provider.id),
    );
  const names = useMemo(
    () =>
      new Map(
        [...(quota?.agents ?? []), ...agents].map((agent) => [
          agent.id,
          agent.name,
        ]),
      ),
    [quota, agents],
  );
  const prices = useMemo(() => planPrices(plans), [plans]);
  // The stretch the shown answer covers: while new filters wait, the old
  // figures keep their own days rather than the newly picked range's.
  const shownSpan = useMemo(
    () =>
      data
        ? { from: Date.parse(data.query.from), to: Date.parse(data.query.to) }
        : span,
    [data, span],
  );
  const traePlan =
    snapshot.settings.quotaSource?.["trae-cn"] === "external-file"
      ? null
      : (snapshot.accounts?.find(
          (a) => a.plan && a.provider === "trae-cn" && a.current !== false,
        )?.plan ?? null);
  const returned = data ? planReturn(data, prices, shownSpan) : null;
  const highlightedVendor = useProviderHighlight(
    active,
    Boolean(data),
    setProviders,
    setHiddenAgentCards,
  );
  const { compared, words: rangeWords } = rangeText(range, span.from, language);
  const single = providers?.length === 1 ? providers[0] : null;
  const billing = snapshot.billing.filter(
    (account) =>
      !providers ||
      providers.some((id) => vendorKey(id) === vendorKey(account.vendor)),
  );
  return (
    <section
      className="statistics-native stats-dashboard"
      style={pageStyle(theme, light)}
      aria-label={t("Usage")}
      aria-busy={loading}
    >
      <FilterBar
        agents={agents}
        selected={providers}
        setSelected={setProviders}
        selectedKinds={selectedKinds}
        setKinds={setKinds}
        kindsLabel={kindsLabel}
        range={range}
        setRange={setRange}
        theme={theme}
        light={light}
        mac={usesMacWords(snapshot)}
      />
      {error && (
        <RefreshFailed
          error={error}
          onRetry={() => setRefresh((value) => value + 1)}
          theme={theme}
        />
      )}
      {indexing ? (
        <IndexingProgress text={indexing} theme={theme} />
      ) : (
        data?.coverage.state === "unavailable" && (
          <Coverage coverage={data.coverage} theme={theme} />
        )
      )}
      <div className="stats-grid">
        <div className="stats-area-figures">
          {unmeasured ? (
            // No row measured: say so instead of a zero, and never leave the
            // figures waiting for an answer that has already arrived.
            <div
              className="stats-figures"
              style={{ padding: "8px 0", fontSize: 12, color: theme.secondary }}
            >
              {t("No recorded usage")}
            </div>
          ) : (
            <Figures
              data={data}
              prices={prices}
              plan={returned}
              compared={compared}
              days={spanDays(shownSpan)}
              agentHasPlan={
                !providers ||
                providers.some((id) => prices.has(id)) ||
                Boolean(data?.planUse.some((use) => prices.has(use.provider)))
              }
              traePlan={traePlan}
              pending={pending.range}
              theme={theme}
            />
          )}
        </div>
        <ActivityCard
          year={year}
          range={data}
          agents={providers}
          selectedDay={range.id === "day" ? range.day : null}
          onSelectDay={(day) => setRange({ id: "day", day })}
          now={end}
          focus={range.id === "1y" ? null : span}
          readBackTo={
            snapshot.indexing?.readBackTo
              ? Date.parse(snapshot.indexing.readBackTo)
              : null
          }
          pending={pending}
          theme={theme}
        />
        <div
          className={`stats-panel stats-area-trend stats-card ${trendLook.className}`}
          style={trendLook.style}
        >
          <TokenUsage
            data={data}
            loading={loading}
            selectedModels={models}
            setModels={setModels}
            selectedProviders={providers}
            setProviders={setProviders}
            // The same chips the top strip offers, so both filters list one
            // set of agents: measured ones, then the local unmeasured ones.
            localAgents={agents}
            theme={theme}
            light={light}
            chartHeight={150}
          />
        </div>
        <AgentBreakdown
          data={data}
          agent={single}
          pending={pending.range}
          theme={theme}
          light={light}
        />
        <PlanList
          data={plans}
          traePlan={traePlan}
          trae={data?.providers.find(
            (p) => p.id === "trae-cn" && p.selectedTokens > 0,
          )}
          agents={providers}
          balances={billing}
          names={names}
          range={
            data && {
              use: data.planUse,
              days: spanDays(shownSpan),
              words: rangeWords,
            }
          }
          highlighted={highlightedVendor}
          pending={pending.range}
          theme={theme}
          light={light}
        />
        <div className="stats-area-cards">
          <AgentCards
            data={data}
            hiddenAgentCards={hiddenAgentCards}
            setHiddenAgentCards={setHiddenAgentCards}
            selectedProviders={providers}
            selectedModels={models}
            label={kindsLabel}
            theme={theme}
            light={light}
            highlightedVendor={highlightedVendor}
            billing={snapshot.billing}
            quota={{ rows, live }}
            names={names}
            pending={pending}
          />
        </div>
      </div>
    </section>
  );
}
