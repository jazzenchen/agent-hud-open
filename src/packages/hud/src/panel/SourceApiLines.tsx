import { moneyAmount } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { useGround } from "../ground";
import type { ApiLine } from "../api-lines";
import { palette, tabular, type Logo } from "./theme";

/** Under an agent's quota: where the balance of each API it spends is. */
export function SourceApiLines({
  lines,
  light,
  Logo,
}: {
  lines: ApiLine[];
  light: boolean;
  Logo: Logo;
}) {
  const colors = palette(useGround(light));
  const { language } = useFormat();
  const t = useT();
  if (!lines.length) return null;
  return (
    <div
      className="hud-source-apis"
      style={{ display: "grid", gap: 4, marginTop: 8 }}
    >
      {lines.map((line) => (
        <div
          key={line.key}
          style={{
            display: "flex",
            alignItems: "center",
            gap: 6,
            fontSize: 12,
            color: colors.secondary,
          }}
        >
          <span
            style={{
              width: 20,
              display: "inline-flex",
              justifyContent: "center",
            }}
          >
            <Logo source={line.vendor} size={12} light={light} />
          </span>
          <span
            style={{
              flex: 1,
              minWidth: 0,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {line.see ? t("See {{name}}", { name: line.name }) : line.name}
          </span>
          {!line.see && line.balance && (
            <span style={{ ...tabular, color: colors.text }}>
              {moneyAmount(
                line.balance.amount,
                line.balance.currency,
                language,
              )}
            </span>
          )}
        </div>
      ))}
    </div>
  );
}
