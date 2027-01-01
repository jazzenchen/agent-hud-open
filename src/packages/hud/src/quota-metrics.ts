import type { Quota, QuotaMeasure } from "@agent-hud/protocol";
import {
  budgetText,
  moneyShort,
  quotaPercent,
  quotaPercentLabel,
  quotaDisplayLabel,
  monthDayTime,
  numberFormat,
  outlookBasisText,
  outlookText,
  relativeWeekdayTime,
  resetLabel,
  samplingHint,
  samplingLabel,
  tokensShort,
  locale,
  translate,
  type FormatSettings,
} from "@agent-hud/ui/format";
import { capacityHint, missing } from "./quota-metric-copy.ts";
import { liveWindow, resetPassed } from "./held-reading.ts";

export interface QuotaMetricReading {
  value: string;
  detail: string;
  hint: string;
  available: boolean;
  selectable: boolean;
  runsOut: boolean;
  projectedPercent: number | null;
  /** Where Core's budget, a steady pace through the cycle, has the used
   * share now, for a mark on the bar; null without one. */
  budgetPercent: number | null;
}

/** A window whose reset is weeks away: a month, or any cycle of four weeks
 * or more. Its reset is a date the person plans by, not a weekday. */
function longWindow(row: Quota) {
  return (
    row.windowKind === "month" ||
    (row.windowDurationSeconds ?? 0) >= 28 * 86_400
  );
}

/** A long window's reset as the local calendar day it falls on: "1月20日" /
 * "Jan 20", never a weekday ("下下下周三"), a time or a year. */
export function resetDayLabel(
  instant: number,
  calendar: FormatSettings["calendar"],
  language: FormatSettings["language"],
) {
  return new Intl.DateTimeFormat(locale(language), {
    timeZone: calendar.timeZone,
    month: "short",
    day: "numeric",
  }).format(instant);
}

/** Open's AgentRow.resetLabel: "—" without a reset, "Pending update" once
 * it has passed with no reading to confirm it, "<1m" inside a minute. A
 * long window names its day instead of counting down: a month's reset falls
 * weeks away, where a weekday only reads as "下下下周三". */
function rowResetLabel(row: Quota, now: number, settings: FormatSettings) {
  const resetAt = row.resetAt ? Date.parse(row.resetAt) : NaN;
  if (Number.isFinite(resetAt)) {
    if (resetAt <= now) return translate(settings.language, "Pending update");
    if (longWindow(row))
      return resetDayLabel(resetAt, settings.calendar, settings.language);
    if (resetAt - now < 60_000) return "<1m";
  }
  return resetLabel(
    Number.isFinite(resetAt) ? resetAt : null,
    now,
    settings.calendar,
    settings.language,
  );
}

/** What a quota row's measure reads: missing quota is "--", other missing
 * measures and details are "—". A reading that shows no level, stale here,
 * has no burn rate, outlook, reply rate, consumption or cost. Formatting only: the UI never
 * assigns session totals or rates to a quota window. */
export function quotaMetric(
  row: Quota,
  measure: QuotaMeasure,
  now: number,
  settings: FormatSettings,
  { includeEstimate = true } = {},
): QuotaMetricReading {
  const { language, calendar } = settings;
  const metrics = row.metrics;
  const result: QuotaMetricReading = {
    value: "—",
    detail: "—",
    available: false,
    selectable: measure === "quota",
    runsOut: false,
    projectedPercent: null,
    budgetPercent: null,
    hint: metrics?.unavailable?.[measure] ?? missing(measure, language),
  };
  const stale = translate(
    language,
    "Last quota reading is stale; refresh this account.",
  );
  const budget = metrics?.budget ?? null;
  const budgetLine = budget ? budgetText(budget, language) : null;
  if (measure === "quota") {
    result.value = "--";
    result.detail = rowResetLabel(row, now, settings);
    if (row.usedPercent != null && !resetPassed(row, now)) {
      result.value = quotaPercentLabel(row.usedPercent, settings.quotaDisplay);
      result.available = true;
      result.hint =
        row.status === "stale"
          ? stale
          : `${row.name}: ${result.value} · ${quotaDisplayLabel(settings.quotaDisplay, language)} · ${result.detail}${budgetLine ? ` · ${budgetLine}` : ""}`;
    } else if (row.status === "stale") {
      result.hint = stale;
    }
    return result;
  }
  if (!liveWindow(row, now)) {
    result.hint = row.status === "stale" ? stale : missing("quota", language);
    return result;
  }
  const outlook = metrics?.outlook;
  result.runsOut =
    outlook?.kind === "exhausted" ||
    (outlook?.kind === "exhausts" && outlook.beforeReset === true);
  if (measure === "burn") {
    const exhaustsAt = outlook?.exhaustsAt
      ? Date.parse(outlook.exhaustsAt)
      : NaN;
    const projected = outlook?.projectedUsedPercent ?? null;
    if (metrics?.burnRatePctPerHour != null) {
      result.value = `${metrics.burnRatePctPerHour.toFixed(1)}%/h`;
      result.available = result.selectable = true;
    } else if (outlook?.basis === "window" && outlook.ratePctPerHour != null) {
      // The cycle's average pace so far, until recent readings give one.
      result.value = `~${outlook.ratePctPerHour.toFixed(1)}%/h`;
      result.available = result.selectable = true;
    }
    result.budgetPercent = budget ? budget.expectedUsedPercent : null;
    const sampling =
      outlook?.kind === "insufficient-data" ? metrics?.sampling : null;
    if (sampling) result.selectable = true;
    const words = outlook
      ? outlookText(
          {
            kind: outlook.kind,
            seconds: Number.isFinite(exhaustsAt)
              ? Math.max(0, (exhaustsAt - now) / 1000)
              : undefined,
            beforeReset: outlook.beforeReset,
          },
          projected,
          language,
        )
      : null;
    // The row gives the time the rest runs out at; the hint, how long it lasts.
    result.detail =
      outlook?.kind === "exhausts" &&
      outlook.beforeReset === true &&
      Number.isFinite(exhaustsAt)
        ? exhaustsAt - now < 7 * 86_400_000
          ? relativeWeekdayTime(exhaustsAt, now, calendar, language)
          : monthDayTime(exhaustsAt, calendar, language)
        : sampling
          ? samplingLabel(sampling.afterReset, language)
          : (words ?? "—");
    result.projectedPercent = result.runsOut ? 100 : projected;
    const basis =
      outlook?.basis === "window"
        ? translate(language, "{{basis}} until readings give the recent pace", {
            basis: outlookBasisText("window", language),
          })
        : outlook?.basis === "recent"
          ? outlookBasisText("recent", language)
          : null;
    const lines = sampling
      ? [
          samplingHint(
            sampling.elapsed,
            sampling.required,
            sampling.afterReset,
            language,
          ),
        ]
      : result.available
        ? [
            `${result.value} · ${words ?? translate(language, "from this quota cycle's readings")}`,
            basis,
          ]
        : [];
    if (lines.length) {
      if (budgetLine) lines.push(budgetLine);
      result.hint = lines.filter(Boolean).join("\n");
    }
  } else if (measure === "tokens" && metrics?.replyRate) {
    const rate = metrics.replyRate;
    // A rate timed by the gaps between calls holds tool runs and the
    // person's time, so it is a floor.
    result.value = `${rate.lowerBound ? "≥" : ""}${rate.tokensPerSecond < 10 ? rate.tokensPerSecond.toFixed(1) : Math.trunc(rate.tokensPerSecond)}/s`;
    result.detail = translate(language, "{{count}} replies", {
      count: rate.calls,
    });
    result.available = result.selectable = true;
    const tokens = numberFormat(locale(language)).format(rate.tokensOut);
    const calls = rate.calls;
    result.hint = rate.lowerBound
      ? translate(
          language,
          "{{tokens}} output tokens over {{calls}} replies from this window's models. The client's log does not time its calls, so each is timed from the call before it (within 120 seconds), tool runs and your time included; the real rate is at least this. Latest hour when available, otherwise the last seven days.",
          { tokens, calls },
        )
      : translate(
          language,
          "{{tokens}} output tokens over {{calls}} replies from this window's models, each timed by its own call as the client's log records it, without tool runs or your time. Latest hour when available, otherwise the last seven days.",
          { tokens, calls },
        );
  } else if (
    measure === "consumed" &&
    metrics?.consumed &&
    metrics.consumed.used >= 0
  ) {
    const used = metrics.consumed;
    result.value = tokensShort(used.used);
    // With a capacity the line reads "used / cap"; without one, the pace.
    result.detail =
      used.capacity != null && used.capacity >= 0
        ? `/ ${tokensShort(used.capacity)}`
        : metrics.tokensPerHour != null
          ? `${tokensShort(Math.round(metrics.tokensPerHour))}/h`
          : "—";
    result.available = result.selectable = true;
    const since = metrics.observedFrom ? Date.parse(metrics.observedFrom) : NaN;
    result.hint = Number.isFinite(since)
      ? used.unit
        ? translate(
            language,
            "Consumed in this quota window ({{unit}}), observed since {{since}}.",
            { unit: used.unit, since: monthDayTime(since, calendar, language) },
          )
        : translate(
            language,
            "Consumed in this quota window, observed since {{since}}.",
            { since: monthDayTime(since, calendar, language) },
          )
      : translate(
          language,
          "Only observed usage in its known cycle is counted.",
        );
    if (
      includeEstimate &&
      metrics.capacityEstimate &&
      used.unit === "tokens" &&
      used.capacity == null
    ) {
      result.hint +=
        "\n" +
        capacityHint(
          metrics.capacityEstimate,
          tokensShort(metrics.capacityEstimate.tokens),
          settings,
        );
    }
  } else if (measure === "cost" && metrics?.cost) {
    const cost = metrics.cost;
    const currencies = Object.keys(cost.amounts).sort();
    if (currencies.length) {
      const first = currencies[0];
      result.value = moneyShort(cost.amounts[first], first, language);
      // A second currency, which is rare, is the detail; else the pace.
      result.detail =
        currencies.length > 1
          ? `+ ${currencies
              .slice(1)
              .map((currency) =>
                moneyShort(cost.amounts[currency], currency, language),
              )
              .join(" + ")}`
          : `${moneyShort(cost.amounts[first] / cost.hours, first, language)}/h`;
      result.available = result.selectable = true;
      result.hint = translate(
        language,
        "List-price estimate for this window's observed current-cycle model usage. Subscription fees are not billed by token. Currencies remain separate.",
      );
      const estimate = metrics.capacityEstimate;
      if (includeEstimate && estimate?.amounts) {
        const value = Object.entries(estimate.amounts)
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([currency, amount]) => moneyShort(amount, currency, language))
          .join(" + ");
        result.hint += "\n" + capacityHint(estimate, value, settings);
      }
    }
  }
  return result;
}

/** The bar fill for a quota row in `measure`: live windows in Burn view
 * (even while a rate is still sampling), and any non-reset-passed window
 * in Quota view (stale rows keep their last bar in grey). */
export function quotaBarPercent(
  row: Quota,
  measure: QuotaMeasure,
  now: number,
  quotaDisplay: FormatSettings["quotaDisplay"],
): number | null {
  const shown =
    measure === "burn"
      ? liveWindow(row, now)
      : row.usedPercent != null && !resetPassed(row, now);
  return shown ? quotaPercent(row.usedPercent, quotaDisplay) : null;
}

export function quotaMetricAvailability(
  rows: readonly Quota[],
  measure: QuotaMeasure,
  now: number,
  settings: FormatSettings,
) {
  const readings = rows.map((row) =>
    quotaMetric(row, measure, now, settings, { includeEstimate: false }),
  );
  const selectable = readings.some((reading) => reading.selectable);
  return {
    selectable,
    hint: selectable
      ? readings.find((reading) => reading.selectable)!.hint
      : [...new Set(readings.map((reading) => reading.hint))].join("\n") ||
        missing(measure, settings.language),
  };
}
