import { projectVisible } from "./panel/session-filters.ts";
import hudDefaults from "@agent-hud/protocol/hud-defaults.json" with { type: "json" };
import type {
  HUDSurface,
  PanelLayout,
  PanelSurface,
  RequestDecision,
  Session,
  Snapshot,
} from "@agent-hud/protocol";
import { agentArtworkKey, agentVendorName } from "./agent-artwork.ts";
import { layoutMarks, restingAgents } from "./resting-agents.ts";
import { recentLabel, recentUsage } from "./recent-usage.ts";
import { balanceLevel, balanceText, visibleBalances } from "./balance-rows.ts";
import {
  heldUsed,
  openWindows,
  tightestWindow,
  windowReading,
} from "./held-reading.ts";
import { shownRows } from "./quota-rows.ts";
import type { GlowEffect, GlowStyle } from "./HUDGlow";
import type { UsageStyle } from "./usage-meter/arcs";
import {
  snapshotLanguage,
  quotaPercentLabel,
  type QuotaDisplay,
} from "@agent-hud/ui/format";
export { agentVendorName } from "./agent-artwork.ts";

export type HUDMode = "notch" | "simple";
export type HUDEdge = "top" | "right" | "bottom" | "left";
/** What an auto-hidden Simple dock leaves at its edge (`scene/rest.ts`);
 * `dock`, from an earlier build, leaves the whole dock. */
export type RestStyle = "dock" | "logos" | "bar" | "hidden";
export type HUDDecision = RequestDecision;

/** Per-screen placement, with the same defaults and limits as ScreenPlacement.swift. */
/** A newer version of the app that the product found: the host's
 * `UpdateNotice`, which every HUD panel shows as an arrow in its footer. */
export interface HUDUpdateNotice {
  version: string;
  settingsPage: string;
}

export interface HUDConfig {
  panelLayout: PanelLayout;
  mode: HUDMode;
  /** The glow round the notch, and round an auto-hide bar: off leaves both
   * without one. The tray's switch hides it until the app quits. */
  glowEnabled: boolean;
  glowStyle: GlowStyle;
  glowEffect: GlowEffect;
  breathSeconds: number;
  idleBreathSeconds: number;
  breathAmplitude: number;
  glowRange: number;
  glowBlur: number;
  glowBrightness: number;
  glowOutwardOnly: boolean;
  glowGridPitch: number;
  glowGridCore: number;
  glowGridFade: number;
  glowGridDensity: number;
  edge: HUDEdge;
  offset: number;
  floatingPosition?: { x: number; y: number } | null;
  /** Native runtime display index; this is not a persistent hardware identity. */
  monitorIndex: number;
  /** This screen has no HUD: no strip, no panel and no cards. */
  hidden: boolean;
  /** This screen's HUD shows no message cards and keeps no tail. */
  hidesMessages: boolean;
  /** Of the messages, this screen's HUD leaves out quota news: a window
   * running low or reset, and resets added to an account. */
  hidesQuotaAlerts: boolean;
  /** This screen's HUD shows no request cards and keeps no head. */
  hidesRequests: boolean;
  /** This screen's HUD plays no flights of messages between agents. */
  hidesFlights: boolean;
  /** This screen's HUD hides while an app or video is full screen on it (macOS). */
  hidesInFullScreen: boolean;
  simpleSize: number;
  simpleGapScale: number;
  ringWidth: number;
  /** How a Simple mark draws its usage: rings, a segmented ring, bars, the
   * number alone, or none, its logo alone. */
  simpleStyle: UsageStyle;
  showsNumbers: boolean;
  greyNumbers: boolean;
  greyNumberOpacity: number;
  shortestWindowFirst: boolean;
  separatesAgents: boolean;
  /** Whether a Simple dock hides against its edge while nothing needs it. */
  autoHide: boolean;
  keepVisibleWhileWorking: boolean;
  /** What an auto-hidden dock leaves at its edge: its logos alone, a bar, or
   * nothing the eye sees. */
  restStyle: RestStyle;
  /** The rest bar's length along the edge and its depth, in points. */
  restBarLength: number;
  restBarThickness: number;
  /** The rest bar's colour: `auto` for the HUD's text colour in its
   * appearance, else a hex colour. */
  restBarColor: string;
  appearance: "dark" | "light" | "system";
  /** How much of the desktop shows through the HUD's panel and cards (legacy fallback). */
  solidTransparency: number;
  /** How much shows through a Simple dock's own ground (legacy fallback). */
  dockTransparency: number;
  /** How much shows through standalone windows (Statistics), 0 to 1. */
  windowTransparency: number;
  /** The resting HUD's look (the Floating dock, and a notch dragged out):
   * style, colour, glass, transparency, corners. */
  hudSurface: HUDSurface;
  /** The hover panel's look: style, colour, glass, transparency, corners,
   * image. */
  panelSurface: PanelSurface;
  /** Glass behind the windows (Statistics, Settings) where the system has
   * it; the HUD and the panel each have their own (`surface.glass`). */
  clearGlass: boolean;
  /** The windows' glass: regular (frosted, darker) or clear. */
  glassStyle: "regular" | "clear";
  glassFollowsSystem: boolean;
  /** A chosen Notch out of the notch (`drawnConfig`), and its logos anywhere. */
  notchOut: boolean;
  notchLogos: boolean;
  notchDocked?: boolean; // Drawn only: that Notch, as a pill of logos (`drawnConfig`).
  /** In the notch, the dock's ends join the notch, which widens to hold
   * them; apart, each stays a bubble of its own beside it. */
  mergesBubbles: boolean;
  hoverDelayMs: number;
  collapseDelayMs: number;
  /** How often the dock's tail lets its oldest message go, in seconds;
   * 0 keeps them until the person lets them go. */
  messageFadeSeconds: number;
  /** Allow the inspector to receive browser picks through native messaging. */
  browserIntegration: boolean;
  /** A bubble at the dock's tail for each copy, which opens the window that
   * sends copies into a session. */
  clipboardBubble: boolean;
  /** How long a copy's bubble stays, in seconds; 0 keeps it. */
  clipboardFadeSeconds: number;
  /** Calls the clipboard window up again: `Alt+KeyZ`; empty for none. */
  clipboardShortcut: string;
  requiresOptionToOpen: boolean;
  openImmediatelyAtTop: boolean;
  sessionList: boolean;
  quotaDetails: boolean;
  resetCountdown: boolean;
  tokenUsage: boolean;
  botLogos: boolean;
  panelWidth: number;
  layoutDensity: "comfortable" | "normal" | "compact";
  /** The panel's sections in order: blocks, tokens and sessions, and the id
   * of each section an agent added to the panel. */
  panelSections: string[];
  panelOrder: string[];
  /** Native host measurements. Only a physical notch can host Notch mode. */
  hasNotch: boolean;
  notchWidth: number;
  notchHeight: number;
  animations: boolean;
}

export const defaultHUDConfig: HUDConfig = hudDefaults as HUDConfig;

/** Whether a dock rests in the notch: on the top edge of a notched screen,
 * in the middle, where the host puts one dropped on the notch (snap.rs). */
export function restsInNotch(
  config: Pick<HUDConfig, "hasNotch" | "edge" | "offset">,
): boolean {
  return (
    config.hasNotch &&
    config.edge === "top" &&
    Math.abs(config.offset - 0.5) < 1e-6
  );
}

/** What the HUD draws: the mode the person chose, except that a Simple dock
 * resting in the notch draws as the notch until it is dragged out (the
 * host's `Screen::mode`), and a Notch dragged out of the notch draws at its
 * edge as a dock of logos in the notch's shape, in the HUD's own style,
 * glass and transparency, with its glow, which auto-hides as a Floating dock
 * does. Dragging never changes the chosen mode. */
export function drawnConfig<T extends HUDConfig>(config: T): T {
  if (config.mode === "notch" && !config.hasNotch)
    return { ...config, mode: "simple", notchOut: false };
  if (config.mode === "simple" && restsInNotch(config))
    return { ...config, mode: "notch" };
  if (config.mode === "notch" && config.notchOut)
    return {
      ...config,
      mode: "simple",
      notchDocked: true,
    };
  return config;
}

export { HUD_METRICS } from "./hud-metrics.ts";

export interface HUDVendor {
  key: string;
  name: string;
  used: number | null;
  /** The last reading's tightest window while every window waits on a failed read; null while `used` stands (`heldUsed`). */
  heldUsed: number | null;
  level: "normal" | "warning" | "critical" | "stale";
  working: number;
  waiting: number;
  balance: string | null;
  /** `balance` as the Simple dock writes it beside the mark, where room is short (`moneyCompact`). */
  balanceShort?: string | null;
  /** What an agent with no window and no balance shows instead: its last 24 hours at list prices, else their tokens (`recentLabel`). */
  usage: string | null;
  quotas: Snapshot["quotas"];
  sessions: Snapshot["sessions"];
}

/** Artwork identity is authoritative: Codex and ChatGPT use one OpenAI mark. */
export function vendorKey(source: string): string {
  return agentArtworkKey(source);
}

export { clientID, restingAgents, sourceID } from "./resting-agents.ts";

/** A session works while its turn runs, or waits on a request: the same
 * working state the dock's marks count. */
export function sessionWorking(session: Pick<Session, "state">): boolean {
  return session.state === "running" || session.state === "waiting";
}

export function keepDockVisible(
  sessions: readonly Session[],
  config: Pick<HUDConfig, "keepVisibleWhileWorking" | "panelLayout">,
): boolean {
  return (
    Boolean(config.keepVisibleWhileWorking) &&
    sessions.some(
      (s) =>
        sessionWorking(s) &&
        projectVisible(s, config.panelLayout.sessions?.projects),
    )
  );
}

const vendorProjections = new WeakMap<Snapshot, Map<HUDMode, HUDVendor[]>>();

export function vendorsFromSnapshot(
  snapshot: Snapshot,
  mode: HUDMode,
): HUDVendor[] {
  const now = Date.now();
  let byMode = vendorProjections.get(snapshot);
  const cached = byMode?.get(mode);
  if (cached) return cached;
  const value = restingAgents(snapshot, mode).map((name) => {
    const key = vendorKey(name);
    const quotas = snapshot.quotas.filter((q) => vendorKey(q.vendor) === key);
    const tightest = tightestWindow(quotas, now);
    const sessions = snapshot.sessions.filter(
      (s) => vendorKey(s.source) === key,
    );
    const balance = quotas.length
      ? undefined
      : snapshot.billing.find((b) => vendorKey(b.vendor) === key);
    const deepseekBalances =
      key === "deepseek" && !quotas.length
        ? snapshot.billing.filter((b) => vendorKey(b.vendor) === key)
        : [];
    return {
      key,
      name: agentVendorName(name),
      // From the windows it can still spend; the level stays the tightest's.
      used: tightestWindow(openWindows(quotas, now), now)?.usedPercent ?? null,
      heldUsed: heldUsed(quotas, now),
      // An agent billed by balance alone takes its balance's level.
      level:
        tightest?.status ??
        balanceLevel(deepseekBalances) ??
        balance?.level ??
        "stale",
      // In flight, as Open counts working: running or waiting on a request.
      working: sessions.filter(sessionWorking).length,
      waiting: snapshot.approvals.filter((a) => vendorKey(a.source) === key)
        .length,
      balance: balanceText(
        deepseekBalances.length ? deepseekBalances : balance ? [balance] : [],
        snapshotLanguage(snapshot),
      ),
      balanceShort: balanceText(
        deepseekBalances.length ? deepseekBalances : balance ? [balance] : [],
        snapshotLanguage(snapshot),
        true,
      ),
      usage:
        quotas.length || balance
          ? null
          : recentLabel(recentUsage(snapshot, key), snapshotLanguage(snapshot)),
      quotas,
      sessions,
    };
  });
  if (!byMode) vendorProjections.set(snapshot, (byMode = new Map()));
  byMode.set(mode, value);
  return value;
}

/** An agent whose number and level follow the windows the panel shows: a row
 * the person hid there no longer sets them (Open #91). Its rings already draw
 * only those (`markWindows`). With the shortest window first, the number
 * follows that window instead of the tightest; the level does not. */
function withShownWindows(
  vendor: HUDVendor,
  config: HUDConfig,
  now: number,
): HUDVendor {
  const shown = shownRows(vendor.quotas, config.panelLayout);
  const shortestFirst = followsShortestWindow(config);
  return shown.length === vendor.quotas.length && !shortestFirst
    ? vendor
    : { ...vendor, ...windowReading(shown, now, shortestFirst) };
}

/** Whether a Simple mark writes its number beside its logo: always as
 * numbers, never as logos alone, else as the screen's Show numbers says
 * (screen.rs `shows_numbers`). */
export function writesNumbers(
  config: Pick<HUDConfig, "simpleStyle" | "showsNumbers">,
): boolean {
  return (
    config.simpleStyle === "numbers" ||
    (config.simpleStyle !== "logos" && config.showsNumbers)
  );
}

/** Whether a screen's numbers follow its shortest window: only where Settings
 * offers the switch, a Simple dock that writes numbers (HUDSection.tsx). A
 * Notch, or a dock without numbers, keeps the tightest (screen.rs
 * `shortest_window_first`). */
export function followsShortestWindow(
  config: Pick<
    HUDConfig,
    "mode" | "simpleStyle" | "showsNumbers" | "shortestWindowFirst"
  >,
): boolean {
  return (
    config.shortestWindowFirst &&
    config.mode === "simple" &&
    writesNumbers(config)
  );
}

/** A window's short name, as Core names it (the Swift `shortName`). */
export function quotaShortName(quota: {
  name: string;
  shortLabel?: string;
}): string {
  return quota.shortLabel || quota.name;
}

/** The share a Simple mark's ring and number show: its chosen live window — the shortest when the screen asks for it, else the tightest — else the one its last reading holds, drawn grey since its level is then "stale". */
export function markUsed(vendor: HUDVendor): number | null {
  return vendor.used ?? vendor.heldUsed;
}

/** The number a Simple HUD writes beside a mark: its chosen window (`markUsed`), else its balance, else its last 24 hours (vendors.rs `meter_label`). */
export function meterLabel(vendor: HUDVendor, display?: QuotaDisplay): string {
  const used = markUsed(vendor);
  return used == null
    ? (vendor.balanceShort ?? vendor.balance ?? vendor.usage ?? "--")
    : quotaPercentLabel(used, display);
}

export { simpleNumberColor, statusColor } from "./mark-colors.ts";

/** HUDAgentOrder.swift: the marks a layout picks, in Settings' agent order; an unavailable list never empties a HUD. */
export function configuredVendors(
  snapshot: Snapshot,
  config: HUDConfig,
): HUDVendor[] {
  const now = Date.now();
  const available = vendorsFromSnapshot(snapshot, config.mode).map((vendor) => {
    if (vendor.quotas.length) return withShownWindows(vendor, config, now);
    if (vendor.key !== "deepseek") return vendor;
    const rows = snapshot.billing.filter(
      (row) => vendorKey(row.vendor) === vendor.key,
    );
    if (!rows.length) return vendor;
    const block = config.panelLayout.blocks?.[`api:${rows[0].vendor}`] ?? {};
    const visible = visibleBalances(rows, block);
    return {
      ...vendor,
      balance: balanceText(visible, snapshotLanguage(snapshot)),
      balanceShort: balanceText(visible, snapshotLanguage(snapshot), true),
      level: balanceLevel(visible) ?? "stale",
      usage: null,
    };
  });
  return layoutMarks(available, config.panelLayout);
}

export function sourcesForMark(snapshot: Snapshot, mark: string): string[] {
  return snapshot.providers
    .filter((provider) => vendorKey(provider.id) === vendorKey(mark))
    .map((provider) => provider.id);
}

export {
  accountRow,
  blockRows,
  inRowOrder,
  quotaAccountKey,
  quotaRowHidden,
  quotaRowKey,
  quotaRowMatches,
  withRowShown,
} from "./quota-rows.ts";
