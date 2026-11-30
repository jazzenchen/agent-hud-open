import type { StatisticsCost } from "@agent-hud/protocol";
import { moneyShort } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";

/** A MausBot chart can show a ledger amount or an explicitly priced estimate. */
export function MausBotCost({
  cost,
  color,
}: {
  cost: StatisticsCost | null;
  color: string;
}) {
  const t = useT();
  const { language } = useFormat();
  const amount = Object.entries(cost?.amounts ?? {})
    .map(([code, value]) => moneyShort(value, code, language))
    .join(" · ");
  return (
    <span style={{ fontSize: 11, color }}>
      {amount
        ? t("Cost") + " " + amount + (cost?.unpricedTokens ? "+" : "")
        : t("No amount data")}
    </span>
  );
}
