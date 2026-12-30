import { useState } from "react";
import type { CustomPlanPrice, PlanPriceRow } from "@agent-hud/protocol";
import { LinkButton, Segments } from "./SettingsControls";
import type { Translate } from "@agent-hud/ui/format";
import { Row } from "./SettingsPrimitives";
import { FormActions, InlineForm, TextInput } from "./SettingsFields";

/** One subscription account's monthly price: 0 is free. */
export function PlanPriceEditor({
  row,
  custom,
  pending,
  t,
  onSave,
  onCancel,
}: {
  row: PlanPriceRow;
  custom: CustomPlanPrice | null;
  pending: boolean;
  t: Translate;
  onSave: (price: CustomPlanPrice | null) => void;
  onCancel: () => void;
}) {
  const startCurrency = custom?.currency ?? row.monthlyPrice?.currency ?? "USD";
  const startMonthly = custom?.monthly ?? row.monthlyPrice?.amount;
  const [currency, setCurrency] = useState<"USD" | "CNY">(
    startCurrency === "CNY" ? "CNY" : "USD",
  );
  const [monthly, setMonthly] = useState(() =>
    typeof startMonthly === "number"
      ? String(Number(startMonthly.toFixed(4)))
      : "",
  );
  const trimmed = monthly.trim();
  const parsed = trimmed === "" ? null : Number(trimmed);
  const valid =
    parsed !== null &&
    Number.isFinite(parsed) &&
    parsed >= 0 &&
    parsed <= 100_000;
  return (
    <InlineForm
      onSubmit={() => {
        if (!valid || pending || parsed === null) return;
        onSave({ currency, monthly: parsed });
      }}
    >
      <Row
        title={t("Monthly price")}
        subtitle={t("0 is free; used for plan value and return ratios.")}
      >
        <Segments
          label={t("Currency")}
          value={currency}
          options={[
            ["USD", "USD"],
            ["CNY", "CNY"],
          ]}
          change={(value) => setCurrency(value as "USD" | "CNY")}
        />
        <TextInput
          label={t("Monthly price")}
          value={monthly}
          change={setMonthly}
          placeholder="0"
          decimal
          width={96}
        />
      </Row>
      <FormActions
        t={t}
        pending={pending}
        ready={valid}
        submit={t("Save")}
        onCancel={onCancel}
        start={
          custom && (
            <LinkButton disabled={pending} onClick={() => onSave(null)}>
              {t("Use the automatic price")}
            </LinkButton>
          )
        }
      />
    </InlineForm>
  );
}
