import { useSyncExternalStore, useState } from "react";
import type { StatisticsTokens } from "@agent-hud/protocol";

import { useT } from "../format-context.tsx";
import {
  DEEPSEEK_FLASH_CNY,
  TRAE_CN_PLANS,
  creditsRetailCNY,
  editReference,
  estimatedApiValue,
  planIdFromLabel,
  sumTurnCredits,
  traePlanById,
  type ReferencePrice,
} from "../lib/measured-usage.ts";

const secondary = { opacity: 0.62 };
const numeric = { fontVariantNumeric: "tabular-nums" as const };
const input = {
  background: "transparent",
  border: "1px solid currentColor",
  borderRadius: 4,
  color: "inherit",
  font: "inherit",
  fontSize: 10,
  padding: "1px 3px",
  minWidth: 0,
  ...numeric,
};

// Persist only a comparison explicitly chosen by the user. The real billing
// tier and the backend price catalogue are never overwritten.
const key = "agenthud.trae-cn.comparison.v1";
const eventName = "hud-trae-comparison";
function subscribe(fn: () => void) {
  window.addEventListener("storage", fn);
  window.addEventListener(eventName, fn);
  return () => {
    window.removeEventListener("storage", fn);
    window.removeEventListener(eventName, fn);
  };
}
function snapshot() {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
type Choices = {
  tier?: string;
  cycle?: "month" | "renewal" | "year";
  reference?: ReferencePrice;
};
function parse(raw: string | null): Choices {
  try {
    const v = JSON.parse(raw ?? "null");
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}
export function useTraePricing(planLabel?: string | null) {
  const v = parse(useSyncExternalStore(subscribe, snapshot, () => null));
  const id =
    planIdFromLabel(typeof v.tier === "string" ? v.tier : null) ??
    planIdFromLabel(planLabel);
  const plan = id ? traePlanById(id) : null;
  const cycle = v.cycle === "year" || v.cycle === "renewal" ? v.cycle : "month";
  const monthly = !plan
    ? null
    : cycle === "year"
      ? plan.yearlyMonthlyCNY
      : cycle === "renewal"
        ? plan.recurringMonthlyCNY
        : plan.monthlyCNY;
  const reference =
    v.reference && typeof v.reference.name === "string"
      ? editReference(DEEPSEEK_FLASH_CNY, v.reference)
      : DEEPSEEK_FLASH_CNY;
  const update = (patch: Choices | null) => {
    try {
      if (patch) localStorage.setItem(key, JSON.stringify({ ...v, ...patch }));
      else localStorage.removeItem(key);
      window.dispatchEvent(new Event(eventName));
    } catch {
      /* the host may disable client storage */
    }
  };
  return {
    reference,
    plan,
    cycle,
    monthly,
    update,
    custom: reference !== DEEPSEEK_FLASH_CNY,
  };
}
export const yuan = (n: number) =>
  n > 0 && n < 0.01 ? "<¥0.01" : "¥" + n.toFixed(2);
export function TraeValue({
  tokens,
  credits = null,
  turns = null,
  planLabel = null,
  compact = false,
  meter,
  settings = false,
}: {
  tokens: Partial<StatisticsTokens> | null;
  credits?: { total: number } | null;
  turns?: readonly { credits?: { amount?: number | null } | null }[] | null;
  planLabel?: string | null;
  compact?: boolean;
  /** Real credits over the whole session (Core's full meter, or a statistics
   * provider's turn meter); a subset is enough for this card. */
  meter?: {
    credits: number | null;
    known: number;
    turns: number;
    running?: number;
    unconfirmed?: number;
    models?: Record<string, number>;
  } | null;
  settings?: boolean;
}) {
  const t = useT();
  const [editor, setEditor] = useState(0);
  const { reference, plan, cycle, monthly, update, custom } =
    useTraePricing(planLabel);
  const setReference = (value: ReferencePrice) => update({ reference: value });
  const estimate = estimatedApiValue(tokens, reference);
  const points = meter
    ? meter.credits
    : (credits?.total ?? sumTurnCredits(turns));
  const retail = creditsRetailCNY(points);
  const partial = meter
    ? meter.known < meter.turns
    : turns?.some((turn) => turn.credits?.amount == null);
  const rates = ["input", "output", "cacheRead", "cacheWrite"] as const;
  const customLabel =
    custom && reference.name === DEEPSEEK_FLASH_CNY.name
      ? t("Custom rates")
      : reference.name;
  /** An edited rate, one field at a time: a blank or a minus keeps the
   * catalogue's own rather than pricing a model at nothing. */
  const patchRate = (
    field: "input" | "output" | "cacheRead" | "cacheWrite",
    value: number,
  ) => {
    if (field === "input")
      setReference(editReference(reference, { input: value }));
    else if (field === "output")
      setReference(editReference(reference, { output: value }));
    else if (field === "cacheRead")
      setReference(editReference(reference, { cacheRead: value }));
    else setReference(editReference(reference, { cacheWrite: value }));
  };
  const rateLabel = {
    input: "Input",
    output: "Output",
    cacheRead: "Cache R",
    cacheWrite: "Cache W",
  } as const;
  const edit = (
    field: "name" | "input" | "output" | "cacheRead" | "cacheWrite",
    width: number,
  ) =>
    field === "name" ? (
      <input
        aria-label={t("Reference")}
        defaultValue={reference.name}
        onBlur={(e) => {
          e.target.value = reference.name;
        }}
        onChange={(event) =>
          setReference(
            editReference(reference, { name: event.target.value.slice(0, 40) }),
          )
        }
        style={{ ...input, width }}
      />
    ) : (
      <input
        aria-label={t(rateLabel[field])}
        type="number"
        step="any"
        min="0"
        key={field}
        defaultValue={reference[field]}
        onChange={(event) => {
          if (event.target.value !== "" && event.target.validity.valid)
            patchRate(field, event.target.valueAsNumber);
        }}
        onBlur={(e) => {
          e.target.value = String(reference[field]);
        }}
        style={{ ...input, width, textAlign: "right" as const }}
      />
    );
  if (!estimate && points == null) return null;
  const row = {
    display: "flex",
    alignItems: "center",
    gap: 10,
    flexWrap: "wrap" as const,
  };
  return (
    <div style={{ fontSize: compact ? 11 : 12, lineHeight: 1.55, minWidth: 0 }}>
      <div style={row}>
        {/* The session header already shows the full turn count. */}
        {meter && !turns && (
          <strong>{t("{{n}} metered turns", { n: meter.turns })}</strong>
        )}
        {points != null && (
          <span style={numeric}>
            {t("Credits")}{" "}
            <strong>
              {partial ? "≥" : ""}
              {points.toFixed(2)}
            </strong>
            {meter?.running ? " · " + t("In progress") : ""}
          </span>
        )}
        {retail != null && (
          <span style={secondary}>
            {t("Add-on equivalent {{amount}}", {
              amount: (partial ? "≥" : "") + yuan(retail),
            })}
          </span>
        )}
        {settings && !!meter?.unconfirmed && (
          <span style={secondary}>
            {t("{{n}} turns without an end signal", { n: meter.unconfirmed })}
          </span>
        )}
        {partial && meter && (
          <span style={secondary}>
            {t("Credit data for {{n}} turns", { n: meter.known })}
          </span>
        )}
        {!settings && estimate && (
          <span style={secondary}>
            {t("API reference")} · {customLabel} ≈{yuan(estimate.amount)}
          </span>
        )}
        {settings && (
          <span style={{ ...secondary, marginLeft: "auto" }}>
            {meter?.models &&
            !Object.keys(meter.models).some(
              (id) => id.toLowerCase() === "trae-cn-model:auto",
            )
              ? t(
                  "Model labels come from TRAE CN usage receipts. API prices are estimates.",
                )
              : t(
                  "API comparison only. Auto does not disclose the routed model.",
                )}
          </span>
        )}
      </div>
      {settings && (
        <details style={{ marginTop: 5 }}>
          <summary style={{ cursor: "pointer", fontSize: 11 }}>
            {t("Compare prices")} · {plan?.name ?? t("Choose plan")}{" "}
            {monthly != null ? yuan(monthly) + " / " + t("31 days") : ""} ·{" "}
            {customLabel}
          </summary>
          <div style={{ ...row, marginTop: 9 }}>
            <select
              aria-label={t("Plan")}
              value={plan?.id ?? ""}
              onChange={(e) => update({ tier: e.target.value })}
              style={{ ...input, fontSize: 12, padding: 4 }}
            >
              <option value="" disabled>
                {t("Choose plan")}
              </option>
              {TRAE_CN_PLANS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
            <select
              aria-label={t("Billing cycle")}
              style={{ ...input, fontSize: 12, padding: 4 }}
              value={cycle}
              onChange={(e) =>
                update({ cycle: e.target.value as Choices["cycle"] })
              }
            >
              <option value="month">{t("Single month")}</option>
              <option value="renewal">{t("Monthly renewal")}</option>
              <option value="year">{t("Yearly, per month")}</option>
            </select>
            <span style={secondary}>
              {t("Subscription list price, prorated over 31 days")}
            </span>
            <button
              type="button"
              onClick={() => {
                update(null);
                setEditor((i) => i + 1);
              }}
              style={{
                ...input,
                padding: "4px 8px",
                cursor: "pointer",
                fontSize: 11,
                marginLeft: "auto",
              }}
            >
              {t("Restore defaults")}
            </button>
          </div>
          <div style={{ ...row, marginTop: 8 }} key={editor}>
            <label>
              {t("Reference")} {edit("name", 115)}
            </label>
            <span style={secondary}>{t("CNY per million tokens")}</span>
            {rates.map((k) => (
              <label key={k}>
                {t(rateLabel[k])} {edit(k, 65)}
              </label>
            ))}
          </div>
        </details>
      )}
    </div>
  );
}
