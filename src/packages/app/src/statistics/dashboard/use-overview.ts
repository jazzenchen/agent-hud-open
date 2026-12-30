import { useEffect, useMemo, useRef, useState } from "react";
import type {
  NativeMethod,
  PlanValueResponse,
  QuotaHistoryResponse,
  StatisticsQuery,
  StatisticsResponse,
  StatisticsTokenKind,
} from "@agent-hud/protocol";
import { useCoreQuery } from "../../lib/use-core-query";
import { storageKeys } from "../../lib/storage-keys";
import {
  addDays,
  dayStart,
  heatmapSpan,
  rangeIds,
  startOfDay,
  type Range,
  type Span,
} from "./model";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;

/** What the Usage page reads from Core: the range for the agents and models
 * picked; the heatmap's year for every agent (the chips list the agents in
 * it, and the heatmap draws the picked ones' series); and the plans. Money
 * always prices every token kind, as the plan value does. Only the latest
 * query and revision publish; no answer updates the Snapshot. */
export function useOverview({
  action,
  quotaScope,
  revision,
  active,
  span,
  end,
  kinds,
  providers,
  models,
  timeZone,
  planRevision,
  quotaSpan,
  reading,
  rangeKey,
}: {
  action: Action;
  quotaScope: string;
  revision: number;
  active: boolean;
  span: Span;
  end: number;
  kinds: StatisticsTokenKind[];
  providers: string[] | null;
  models: string[] | null;
  timeZone: string;
  /** Changes with the ledger, signed-in accounts or their plans. */
  planRevision: string;
  /** The quota days' stretch: its first local midnight to the latest reading. */
  quotaSpan: { from: number; to: number };
  /** The history is being read: a stretch with nothing in it yet counts as
   * not answered, so the page shows grey placeholders, not "no usage". */
  reading: boolean;
  /** The picked range ("30d", or the day picked): with the filters, what
   * makes a shown answer outdated, unlike its end moving with the clock. */
  rangeKey: string;
}) {
  const checked = async (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => {
    const response = (await action(method, params)) as StatisticsResponse;
    if (response.dataRevision < revision)
      throw new Error(
        "Statistics are catching up with the current ledger. Try refreshing again.",
      );
    return response;
  };
  const query: StatisticsQuery = useMemo(
    () => ({
      from: new Date(span.from).toISOString(),
      to: new Date(span.to).toISOString(),
      bucketMinutes: span.bucketMinutes,
      tokenKinds: kinds,
      costKinds: "all",
      ...(providers === null ? {} : { providers }),
      ...(models === null ? {} : { models }),
      timeZone,
    }),
    [span, kinds, providers, models, timeZone],
  );
  const filters = JSON.stringify({ kinds, providers, models, timeZone });
  const range = useCoreQuery<StatisticsResponse>(
    checked,
    "statistics",
    query,
    active,
    revision,
    `${rangeKey}|${filters}`,
  );
  // The heatmap's year is asked again as the quarter hour turns, when the
  // page is seen again and when its filters change, not at every change in
  // the ledger: a year of days built again every few seconds while agents
  // work cost more than the rest of the page. It runs to the end of the
  // current quarter hour, so today takes in what comes until it turns.
  // While the history is still being read it follows every change.
  const seen = useSeen(active);
  const yearEnd = Math.ceil(end / QUARTER_MS) * QUARTER_MS;
  const yearQuery: StatisticsQuery = useMemo(() => {
    const { from, to } = heatmapSpan(yearEnd);
    return {
      from: new Date(from).toISOString(),
      to: new Date(to).toISOString(),
      bucketMinutes: 1440,
      tokenKinds: kinds,
      costKinds: "all",
      timeZone,
    };
  }, [yearEnd, kinds, timeZone]);
  const year = useCoreQuery<StatisticsResponse>(
    action,
    "statistics",
    yearQuery,
    active,
    reading ? `${seen}|${revision}` : seen,
    JSON.stringify({ kinds, timeZone }),
  );
  const plans = useCoreQuery<PlanValueResponse>(
    action,
    { method: "plan_value", scope: quotaScope },
    { hiddenModels: [] },
    active,
    planRevision,
  );
  const quota = useCoreQuery<QuotaHistoryResponse>(
    action,
    { method: "quota_history", scope: quotaScope },
    {
      from: new Date(quotaSpan.from).toISOString(),
      to: new Date(quotaSpan.to).toISOString(),
    },
    active,
    undefined,
    rangeKey,
  );
  // Each answer a filter change waits for, and how long the last one took.
  const pending = useMemo(
    () => ({
      range: { active: range.pending, expected: range.expected },
      year: { active: year.pending, expected: year.expected },
      quota: { active: quota.pending, expected: quota.expected },
    }),
    [
      range.pending,
      range.expected,
      year.pending,
      year.expected,
      quota.pending,
      quota.expected,
    ],
  );
  const empty = (data: StatisticsResponse | null) =>
    reading && data && !data.buckets.some((bucket) => bucket.selectedTokens > 0)
      ? null
      : data;
  return {
    data: empty(range.data),
    quota: quota.data,
    error: range.error,
    loading: !range.data && !range.error && range.fetching,
    year: empty(year.data),
    plans: plans.data,
    pending,
  };
}

const QUARTER_MS = 15 * 60_000;

/** How many times the page has come back into sight. */
function useSeen(active: boolean) {
  const [seen, setSeen] = useState(0);
  const was = useRef(active);
  useEffect(() => {
    if (active && !was.current) setSeen((count) => count + 1);
    was.current = active;
  }, [active]);
  return seen;
}

/** The page's range, kept between visits; a day picked on the heatmap is
 * not kept. */
export function useSavedRange(): [Range, (range: Range) => void] {
  const [range, setRange] = useState<Range>(() => {
    try {
      const id = localStorage.getItem(storageKeys.statisticsRange);
      if (id && (rangeIds as string[]).includes(id)) return { id } as Range;
    } catch {
      // A page without storage starts at 30 days.
    }
    return { id: "30d" };
  });
  const keep = (next: Range) => {
    setRange(next);
    if (next.id !== "day")
      try {
        localStorage.setItem(storageKeys.statisticsRange, next.id);
      } catch {
        // The range is a convenience; nothing to keep without storage.
      }
  };
  return [range, keep];
}

/** The quota days' stretch for the page's range: the range's days up to its
 * last, a week at the least, running to the latest reading so a window read
 * again moves its end. */
export function useQuotaSpan(
  range: Range,
  end: number,
  quotas: { id: string; observedAt?: string | null }[],
  active: boolean,
) {
  const readings = quotas
    .map((quota) => `${quota.id}@${quota.observedAt ?? ""}`)
    .join("|");
  const [latest, setLatest] = useState(end);
  useEffect(() => {
    if (active) setLatest(Date.now());
  }, [end, readings, active]);
  const last = range.id === "day" ? dayStart(range.day) : startOfDay(end);
  const count = { "30d": 30, "90d": 90, "1y": 365 }[range.id as string] ?? 7;
  const first = addDays(last, 1 - count);
  const to = Math.min(latest, addDays(last, 1));
  const span = useMemo(() => ({ from: first, to }), [first, to]);
  return { first, count, span };
}
