import type { CSSProperties } from "react";
import { tokensShort } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { useGround } from "../ground";
import { recentCost, type RecentUsage } from "../recent-usage";
import { palette } from "./theme";

/** "Last 24 hours · 9.6M Token · ≈$1.20": what an agent used when its block
 * has no reading of its own to show, a quota block with no window or a
 * balance card whose balance doesn't cover its calls (#5, #295). */
export function RecentLine({
  recent,
  light,
  style,
}: {
  recent: RecentUsage;
  light: boolean;
  style?: CSSProperties;
}) {
  const colors = palette(useGround(light));
  const { language } = useFormat();
  const t = useT();
  const money = recentCost(recent, language);
  return (
    <div
      className="hud-source-recent"
      title={
        recent.unpricedTokens > 0
          ? t(
              "{{tokens}} of these tokens came from models with no API list price and are not in the cost",
              {
                tokens: new Intl.NumberFormat("en").format(
                  recent.unpricedTokens,
                ),
              },
            )
          : undefined
      }
      style={{
        display: "flex",
        justifyContent: "space-between",
        gap: 8,
        color: colors.secondary,
        ...style,
      }}
    >
      <span>{t("Last 24 hours")}</span>
      <strong style={{ color: colors.text }}>
        {`${tokensShort(recent.tokens)} Token`}
        {money ? ` · ${money}` : ""}
      </strong>
    </div>
  );
}
