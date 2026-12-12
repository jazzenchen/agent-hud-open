// What a quota row's measure says when it has no value, where Core gave no
// reason of its own; kept apart from the readings, as quota-alert-copy is.
import type { QuotaMeasure, QuotaMetrics } from "@agent-hud/protocol";
import {
  locale,
  monthDayTime,
  numberFormat,
  translate,
  type FormatSettings,
  type Language,
} from "@agent-hud/ui/format";

export function capacityHint(
  estimate: NonNullable<QuotaMetrics["capacityEstimate"]>,
  value: string,
  { calendar, language }: FormatSettings,
) {
  const percent = numberFormat(locale(language), {
    style: "percent",
    maximumFractionDigits: 1,
  }).format(estimate.usedPercent / 100);
  return translate(
    language,
    "At this rate, a full quota is about {{value}}. From {{from}} to {{to}}, the account used {{percent}} of its quota. Usage and costs are estimated from this computer only. Usage on other devices also counts toward the quota.",
    {
      value,
      percent,
      from: monthDayTime(Date.parse(estimate.from), calendar, language),
      to: monthDayTime(Date.parse(estimate.to), calendar, language),
    },
  );
}

/** Why a measure has no value, where Core gave no reason of its own. */
export function missing(measure: QuotaMeasure, language: Language) {
  switch (measure) {
    case "quota":
      return translate(
        language,
        "No current quota reading is available for this window.",
      );
    case "burn":
      return translate(
        language,
        "Burn rate needs readings spanning the minimum sampling interval in this quota cycle.",
      );
    case "tokens":
      return translate(
        language,
        "Reply rate needs at least 3 timed replies from this window's models, 5 seconds in all: each timed by its log, or from the same log's call before it within 120 seconds.",
      );
    case "consumed":
      return translate(
        language,
        "Consumed needs the source's tally, or a known quota cycle with matching model usage.",
      );
    case "cost":
      return translate(
        language,
        "This estimate needs a known quota cycle, matching model usage and list prices for its models.",
      );
  }
}
