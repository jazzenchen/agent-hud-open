import type { MutableRefObject } from "react";
import { usePanelServices } from "../PanelContext";
import { activityOf, hasActivity } from "../panel/session-activity";
import { quotaDisplayLabel, translate } from "@agent-hud/ui/format";
import { useFormat } from "@agent-hud/ui/format-context";
import { BotMark } from "../BotMark";
import { botState, facingFromEdge, isAttention } from "../bots/bot-state";
import type { DockMemory, Direction } from "../bots/mark-director";
import { horizontal, type HUDRect, type StripMetrics } from "../geometry";
import { useMarkLevelText } from "../ground";
import {
  markUsed,
  meterLabel,
  simpleNumberColor,
  vendorKey,
  writesNumbers,
  type HUDConfig,
  type HUDEdge,
  type HUDVendor,
} from "../model";
import { isRingStyle } from "../usage-meter/arcs";
import { MarkBars, MarkRing, markItems } from "../usage-meter/mark-usage";
import { compactMark } from "./rest-style";
import type { HUDNativePointer } from "./useHUDInteraction";

const clampedSize = (size: number) => Math.max(12, Math.min(60, size));

/** One agent's mark on a dock: its bot or logo, with its usage as rings,
 * bars or a number in Simple mode unless it draws logos alone, and a dot
 * while it waits for an answer.
 * On a dock that rests as its logos, `compact` folds it down to its logo. */
export function AgentMark({
  vendor,
  index,
  config,
  edge,
  strip,
  metrics,
  light,
  dragVisual,
  hovered,
  pointerInside,
  open,
  sender,
  focusedVendor,
  botDirections,
  dockMemory,
  nativePointer,
  reduceMotion,
  setHovered,
  pin,
  compact,
  ground,
}: {
  vendor: HUDVendor;
  index: number;
  config: HUDConfig;
  edge: HUDEdge;
  strip: HUDRect;
  metrics: StripMetrics;
  light: boolean;
  /** The ground the mark sits on, which rings its waiting dot; the notch's
   * black, or the look's solid, where none is given. */
  ground?: string;
  dragVisual: boolean;
  hovered: string | null;
  pointerInside: boolean;
  open: boolean;
  sender?: { source: string };
  focusedVendor?: HUDVendor;
  botDirections?: Record<string, Direction>;
  dockMemory: MutableRefObject<DockMemory>;
  nativePointer?: HUDNativePointer;
  reduceMotion: boolean;
  setHovered: (key: string | null) => void;
  pin: (key?: string) => void;
  /** Folded to its logo; undefined where the dock never rests as its logos. */
  compact?: boolean;
}) {
  const format = useFormat();
  const { quotaDisplay } = format;
  const prefs = usePanelServices()?.sources;
  const running = vendor.sessions.filter((s) =>
    hasActivity(activityOf(s, prefs, vendor.liveStatus), "running"),
  ).length;
  const runningLabel = running
    ? " · " + translate(format.language, "Running") + " " + running
    : "";
  // A ring's figure is text: on a see-through ground, its level's see-through shade.
  const figureColor = useMarkLevelText(light);
  const parts =
    compact === undefined ? null : compactMark(compact, metrics, reduceMotion);
  const bars = config.mode === "simple" && metrics.bar > 0 && (
    <MarkBars
      items={markItems(vendor, quotaDisplay, config.panelLayout)}
      length={metrics.bar}
      height={metrics.mark}
      size={clampedSize(config.simpleSize)}
      ringWidth={config.ringWidth}
      light={light}
      reduceMotion={reduceMotion}
    />
  );
  const figure = config.mode === "simple" &&
    !config.notchDocked &&
    writesNumbers(config) && (
      <span
        style={{
          color: simpleNumberColor(config, light, figureColor(vendor.level)),
          fontSize: metrics.font,
          fontWeight: 400,
          fontVariantNumeric: "tabular-nums",
          whiteSpace: "nowrap",
          textAlign: "right",
          minWidth: horizontal(edge) ? undefined : metrics.label,
        }}
      >
        {meterLabel(vendor, quotaDisplay)}
      </span>
    );
  return (
    <button
      type="button"
      className="hud-agent-mark"
      aria-label={
        `${vendor.name}, ${meterLabel(vendor, quotaDisplay)} ${markUsed(vendor) == null ? "" : quotaDisplayLabel(quotaDisplay, format.language)}` +
        runningLabel
      }
      onPointerEnter={() => {
        if (hovered !== vendor.key) {
          setHovered(vendor.key);
        }
      }}
      // The HUD takes keys only for a text field, so focus here never comes
      // from the person: let it go, with no ring and nothing opened.
      tabIndex={-1}
      onFocus={(event) => event.currentTarget.blur()}
      onClick={() => pin(vendor.key)}
      style={{
        position: "relative",
        zIndex: 1,
        border: 0,
        padding: 0,
        color: "inherit",
        background: "transparent",
        display: "flex",
        alignItems: "center",
        gap: metrics.labelGap,
        flexShrink: 0,
        cursor: dragVisual
          ? "grabbing"
          : config.separatesAgents
            ? "pointer"
            : "default",
        ...parts?.button,
      }}
    >
      <span
        style={{
          width: metrics.mark,
          height: metrics.mark,
          display: "inline-grid",
          placeItems: "center",
          position: "relative",
          ...parts?.mark,
        }}
      >
        {config.mode === "simple" &&
          !config.notchDocked &&
          isRingStyle(config.simpleStyle) && (
            <MarkRing
              style={config.simpleStyle}
              items={markItems(vendor, quotaDisplay, config.panelLayout)}
              size={metrics.mark}
              ringWidth={config.ringWidth}
              light={light}
              reduceMotion={reduceMotion}
              styles={parts?.ring}
            />
          )}
        <BotMark
          source={vendor.key}
          size={metrics.logo}
          light={light}
          enabled={config.botLogos}
          hovered={
            ((hovered === vendor.key && pointerInside) ||
              (open &&
                !sender &&
                (!focusedVendor || focusedVendor.key === vendor.key))) &&
            !dragVisual
          }
          state={(() => {
            const state =
              botDirections?.[vendor.key]?.state ??
              botState({
                look:
                  vendor.waiting > 0
                    ? "permission"
                    : vendor.working > 0
                      ? "plain"
                      : "idle",
              });
            const facesCard = sender
              ? vendorKey(sender.source) === vendor.key
              : open && (!focusedVendor || focusedVendor.key === vendor.key);
            return {
              ...state,
              facing:
                isAttention(state.look) && facesCard
                  ? facingFromEdge(edge)
                  : null,
            };
          })()}
          cue={(() => {
            const direction = botDirections?.[vendor.key];
            return direction
              ? dockMemory.current.cue(
                  vendor.key,
                  direction.cue,
                  direction.state.badge,
                  performance.now() / 1000,
                )
              : null;
          })()}
          staysBot={false}
          aim={
            nativePointer?.point
              ? (() => {
                  const centerX =
                    strip.x +
                    (horizontal(edge)
                      ? metrics.centers[index]
                      : metrics.padding.left + metrics.mark / 2);
                  const centerY =
                    strip.y +
                    (horizontal(edge)
                      ? metrics.padding.top + metrics.mark / 2
                      : metrics.centers[index]);
                  const dx = nativePointer.point!.x - centerX,
                    dy = nativePointer.point!.y - centerY,
                    distance = Math.hypot(dx, dy);
                  return distance < 1
                    ? ([0, 0] as const)
                    : ([dx / (distance + 120), dy / (distance + 120)] as const);
                })()
              : undefined
          }
        />
        {running > 0 && (
          <span
            aria-hidden="true"
            style={{
              position: "absolute",
              top: -2,
              right: -2,
              background: "#197447",
              color: "white",
              borderRadius: 10,
              minWidth: 13,
              height: 13,
              font: "600 10px/13px system-ui",
              textAlign: "center",
              boxShadow:
                "0 0 0 1px " + (ground ?? (light ? "#f8f8fa" : "#000")),
            }}
          >
            {running > 9 ? "9+" : running}
          </span>
        )}
        {vendor.waiting > 0 && (
          <span
            aria-hidden="true"
            style={{
              position: "absolute",
              right: -2,
              bottom: -2,
              width: 8,
              height: 8,
              borderRadius: "50%",
              background: "#e9a16d",
              // Cut out of the ground it sits on: over glass, see-through
              // as that ground is, like a badge on the system's own glass.
              boxShadow: `0 0 0 2px ${ground ?? (light ? "#f8f8fa" : "#000")}`,
            }}
          />
        )}
      </span>
      {parts
        ? (bars || figure) && (
            <span aria-hidden={compact || undefined} style={parts.figures}>
              {bars}
              {figure}
            </span>
          )
        : bars}
      {!parts && figure}
    </button>
  );
}
