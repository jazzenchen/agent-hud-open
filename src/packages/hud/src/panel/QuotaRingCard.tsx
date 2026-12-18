/* One account's windows as a ring with its legend: concentric rings or a
 * segmented ring on the left, then a line per window, its name on the left
 * and its figure and reset on the right. Pointing at a line lights its arc. */
import { useState } from "react";
import { useReducedMotion } from "motion/react";
import type { Quota } from "@agent-hud/protocol";
import { useFormat } from "@agent-hud/ui/format-context";
import {
  quotaDisplayLabel,
  quotaPercent,
  quotaPercentLabel,
} from "@agent-hud/ui/format";
import { quotaMetric } from "../quota-metrics";
import { quotaShortName } from "../model";
import { usePanelServices } from "../PanelContext";
import { useGround } from "../ground";
import { MAX_USAGE_ITEMS, type RingStyle } from "../usage-meter/arcs";
import { UsageRing } from "../usage-meter/UsageRing";
import { FittingName } from "./FittingName";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@agent-hud/ui/components/tooltip";
import { palette, type Measure } from "./theme";
import { levelFill, markLevelText } from "../tokens";
import { liveWindow, resetPassed } from "../held-reading";

/** The ring's diameter and line for each `ringSize`. */
const RINGS = {
  small: { size: 40, width: 4 },
  medium: { size: 52, width: 5 },
  large: { size: 60, width: 6 },
} as const;
/** A compact block's ring: one size in every block, larger than a legend's. */
const COMPACT_RING = { size: 72, width: 7 };

/** The window with the largest share: the one a ring's figure shows.
 * Live windows stand before stale ones; a window whose reset has passed is
 * left out. */
export function mostUsed(rows: Quota[], now = Date.now()): Quota | undefined {
  const live = rows.filter((row) => liveWindow(row, now));
  const pool = live.length
    ? live
    : rows.filter((row) => row.usedPercent != null && !resetPassed(row, now));
  return pool.reduce<Quota | undefined>(
    (a, b) =>
      b.usedPercent != null && (!a || b.usedPercent > (a.usedPercent ?? -1))
        ? b
        : a,
    undefined,
  );
}

/** Under a compact block's ring: when its most used window resets. */
export function RingReset({
  rows,
  now,
  light,
}: {
  rows: Quota[];
  now: number;
  light: boolean;
}) {
  const colors = palette(useGround(light));
  const format = useFormat();
  const most = mostUsed(rows, now);
  const reset = most ? quotaMetric(most, "quota", now, format).detail : "";
  if (!reset) return null;
  return (
    <span
      style={{
        fontSize: 11,
        lineHeight: "13px",
        textAlign: "center",
        color: colors.secondary,
        whiteSpace: "nowrap",
        overflow: "hidden",
        textOverflow: "ellipsis",
      }}
    >
      {reset}
    </span>
  );
}

export function QuotaRingCard({
  rows,
  style,
  ringSize = "medium",
  measure,
  now,
  light,
  showReset,
  onStats,
  legend = true,
  color,
}: {
  rows: Quota[];
  style: RingStyle;
  ringSize?: keyof typeof RINGS;
  /** false draws the ring alone, its windows' lines shown on pointing at it. */
  legend?: boolean;
  measure: Measure;
  now: number;
  light: boolean;
  showReset: boolean;
  onStats?: () => void;
  color?: string;
}) {
  const ground = useGround(light),
    colors = palette(ground),
    format = useFormat(),
    services = usePanelServices(),
    reduceMotion = useReducedMotion() ?? false,
    [lit, setLit] = useState<number | null>(null);
  const ring = legend ? (RINGS[ringSize] ?? RINGS.medium) : COMPACT_RING;
  const drawn = rows.slice(0, MAX_USAGE_ITEMS);
  // The ring is a fill; its figure and the legend's figures are text.
  const fill = (row: Quota) =>
    color ??
    (row.status === "stale"
      ? colors.secondary
      : levelFill(row.status === "normal" ? "ok" : row.status, ground));
  const figure = (row: Quota) =>
    color ??
    (row.status === "stale"
      ? colors.secondary
      : markLevelText(row.status, ground));
  const tightest = mostUsed(drawn, now);
  // Alone, the ring's figure is the picked measure's, as the lines' would be.
  const figureText = tightest
    ? !legend && measure !== "quota"
      ? quotaMetric(tightest, measure, now, format).value
      : quotaPercentLabel(tightest.usedPercent, format.quotaDisplay)
    : "--";
  const lines = rows
    .map((row) => {
      const metric = quotaMetric(row, measure, now, format);
      return [
        quotaShortName(row),
        metric.value,
        showReset || measure !== "quota" ? metric.detail : "",
      ]
        .filter(Boolean)
        .join("  ");
    })
    .join("\n");
  const clickable = Boolean(services?.selectProvider || onStats);
  const open = () => {
    services?.selectProvider?.(rows[0].vendor);
    onStats?.();
  };
  const card = (
    <div
      className="hud-quota-ring-card"
      role={clickable ? "button" : undefined}
      tabIndex={clickable ? 0 : undefined}
      onClick={clickable ? open : undefined}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: legend ? undefined : "center",
        gap: 20,
        padding: "2px 4px",
        borderRadius: 6,
        cursor: clickable ? "pointer" : undefined,
      }}
    >
      <div
        role="img"
        aria-label={drawn
          .map(
            (row) =>
              `${row.name} · ${quotaDisplayLabel(format.quotaDisplay, format.language)} · ${quotaMetric(row, "quota", now, format).value}`,
          )
          .join(", ")}
        style={{
          position: "relative",
          width: ring.size,
          height: ring.size,
          flex: "none",
        }}
      >
        <UsageRing
          style={style}
          items={drawn.map((row) => ({
            percent: resetPassed(row, now)
              ? null
              : quotaPercent(row.usedPercent, format.quotaDisplay),
            color: fill(row),
          }))}
          spec={{
            size: ring.size,
            width: ring.width,
            hole: ring.size * 0.56,
            gap: 3,
          }}
          track={colors.track}
          highlight={lit}
          reduceMotion={reduceMotion}
          styles={{ position: "absolute", inset: 0 }}
        />
        <span
          style={{
            position: "absolute",
            inset: 0,
            display: "grid",
            placeItems: "center",
            fontSize: !legend
              ? figureText.length > 4
                ? 12
                : 15
              : figureText.length > 4
                ? 10
                : ring.size >= 60
                  ? 13
                  : 11,
            fontWeight: 600,
            fontVariantNumeric: "tabular-nums",
            color: tightest ? figure(tightest) : colors.secondary,
          }}
        >
          {figureText}
        </span>
      </div>
      {legend && (
        <div
          onMouseLeave={() => setLit(null)}
          style={{
            flex: 1,
            minWidth: 0,
            display: "grid",
            gridTemplateColumns: "minmax(0, 1fr) auto auto",
            columnGap: 18,
            rowGap: 3,
            alignItems: "center",
            fontSize: 12,
          }}
        >
          {rows.map((row, i) => {
            const metric = quotaMetric(row, measure, now, format),
              dim = lit != null && lit !== i,
              cell = {
                opacity: dim ? 0.45 : 1,
                transition: reduceMotion ? undefined : "opacity 0.18s",
              };
            return (
              <div
                key={row.id}
                title={metric.hint}
                onMouseEnter={() => setLit(i < MAX_USAGE_ITEMS ? i : null)}
                style={{ display: "contents" }}
              >
                <FittingName
                  name={row.name}
                  short={quotaShortName(row)}
                  style={{ ...cell, color: colors.text }}
                />
                <strong
                  style={{
                    ...cell,
                    color: figure(row),
                    fontWeight: 600,
                    fontVariantNumeric: "tabular-nums",
                    textAlign: "right",
                  }}
                >
                  {metric.value}
                </strong>
                <span
                  style={{
                    ...cell,
                    fontSize: 11,
                    color: colors.secondary,
                    textAlign: "right",
                    whiteSpace: "nowrap",
                  }}
                >
                  {showReset || measure !== "quota" ? metric.detail : ""}
                </span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
  if (!legend)
    return (
      <TooltipProvider delayDuration={200}>
        <Tooltip>
          <TooltipTrigger asChild>{card}</TooltipTrigger>
          <TooltipContent side="top" style={{ whiteSpace: "pre-line" }}>
            {lines}
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
    );
  return card;
}
