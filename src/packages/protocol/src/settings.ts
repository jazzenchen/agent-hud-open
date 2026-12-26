// The app's settings and the HUD panel's layout.
import type { CustomPlanPrice, CustomPrice } from "./prices-relays.ts";

export type ApprovalWaitMinutes = 1 | 3 | 5 | 10 | 30 | 60;
/** A surface's style: dark, light, the system's, or a colour of its own
 * (`backgroundColor`), whose text is dark or light as the colour needs. */
export type SurfaceAppearance = "dark" | "light" | "system" | "custom";
/** Glass behind a surface: none, regular, clear, or clear glass whose
 * transparency follows System Settings. */
export type SurfaceGlass = "off" | "system" | "regular" | "clear";
export type SurfaceFit = "cover" | "contain" | "fill";
/** The look of the resting HUD (the Floating dock, and a notch dragged out
 * of the notch); a screen inherits field by field from `"all"`. */
export interface HUDSurface {
  appearance?: SurfaceAppearance;
  backgroundColor?: string;
  glass?: SurfaceGlass;
  transparency?: number;
  /** Its corners, in points; unset, the HUD's follow its Size and the
   * panel's are 26. Never drawn past fully round. */
  cornerRadius?: number;
}
/** The look of the hover panel, which can also lay an image behind it. */
export interface PanelSurface extends HUDSurface {
  backgroundImage?: string;
  backgroundFit?: SurfaceFit;
  backgroundImageOpacity?: number;
  backgroundBlur?: number;
}
export interface PanelBlockLayout {
  /**
   * `rings` are concentric (年轮) and `segments` split one ring (分段环), one
   * per account; a layout saved before them says `ring`, read as `rings`. */
  widget?: "bar" | "rings" | "segments" | "ring" | "number" | "chart";
  hidden?: boolean;
  hiddenRows?: string[];
  hiddenAccounts?: string[];
  rows?: string[];
  accounts?: string[];
  countdown?: boolean;
  columns?: number;
  ringSize?: "small" | "medium" | "large";
  /** false draws `rings` and `segments` as the ring alone, the most used
   * window's figure inside, the header and picker kept. */
  legend?: boolean;
  /** How much of a line it takes; blocks asking the same share one where each
   * keeps enough room. */
  span?: "full" | "half" | "third" | "quarter" | "fifth" | "sixth";
  period?: "day" | "week" | "month";
}
/** The panel's own sections. The quota history and the plan value show only
 * once `sections` names them (`addedSections`). */
export type PanelSectionId =
  "blocks" | "tokens" | "sessions" | "quotaHistory" | "planValue";
/** What the quota history or the plan value in the panel shows. */
export interface PanelFilterLayout {
  /** Only these agents' windows or plans. */
  agents?: string[];
  /** Model ids whose windows (once every one spending a window is hidden)
   * or calls are left out. */
  hiddenModels?: string[];
}
export interface PanelLayout {
  order?: string[];
  sections?: PanelSectionId[];
  hiddenSections?: PanelSectionId[];
  countdown?: boolean;
  blocks?: Record<string, PanelBlockLayout>;
  style?: {
    spacing?: "compact" | "regular" | "roomy";
    separators?: boolean;
    width?: number;
    backgroundColor?: string;
    backgroundOpacity?: number;
    backgroundImage?: string;
    backgroundFit?: "cover" | "contain" | "fill";
    backgroundImageOpacity?: number;
    backgroundBlur?: number;
  };
  sessions?: {
    limit?: number;
    period?: "day" | "week";
    agents?: string[];
    projects?: string[];
  };
  tokens?: {
    period?: "day" | "week" | "month";
    agents?: string[];
    models?: string[];
    /** Model IDs hidden from the chart; unseen models stay visible by default. */
    hiddenModels?: string[];
    /** Preferred model order; newly observed models follow in their natural order. */
    modelOrder?: string[];
    title?: string;
    header?: boolean;
    unit?: string;
  };
  quotaHistory?: PanelFilterLayout & { period?: "day" | "week" | "month" };
  planValue?: PanelFilterLayout;
  hud?: { agents?: string[] };
  /** Controls an agent added from get_hud's catalog, by id; `sections` and `order`
   * place them among the panel's sections or its blocks. */
  custom?: Record<string, PanelNode>;
}
/** One control of an agent's own: its type, its fields and, for a row, column,
 * grid or repeat, its children. */
export interface PanelNode {
  id?: string;
  type: string;
  children?: PanelNode[];
  [field: string]: unknown;
}
export interface SourcePreferences {
  live?: boolean;
  reminders?: boolean;
}
/** `off`: no quota; `official`: only the agent's own app; `full`: also other
 * apps' sign-ins and the vendor's web service. */
export type QuotaReadingLevel = "off" | "official" | "full";
/** A step of a reading clock's slider, left to right (agents `pace`). */
export type QuotaPaceStep =
  "15s" | "30s" | "1m" | "3m" | "5m" | "15m" | "30m" | "1h" | "manual";
/** How one clock reads on its own: its step, and whether each reading is
 * moved later by a random spread. */
export interface QuotaPace {
  every: QuotaPaceStep;
  spread: boolean;
}

export interface AppSettings {
  /** Live status and completion reminders for every client that has not
   * been set on its own page (`SourcePreferences.live`). Default on. */
  liveStatus?: boolean;
  /** Approval requests and questions answered in the HUD, for every client
   * not in `answerOn` or `answerOff`. Default on. */
  answerInHud?: boolean;
  /** Clients (`ClientRow.id`) turned on for answering in the HUD on their
   * own page, whatever `answerInHud` says. */
  answerOn?: string[];
  /** Clients (`ClientRow.id`) turned off for answering in the HUD on their
   * own page, whatever `answerInHud` says. */
  answerOff?: string[];
  /** Permission requests allowed at once, with no card, for every client
   * not in `autoApproveOn` or `autoApproveOff`; only for clients answered in
   * the HUD. Questions and plans still wait. Default off. */
  autoApprove?: boolean;
  /** Clients (`ClientRow.id`) turned on for approving automatically on their
   * own page, whatever `autoApprove` says. */
  autoApproveOn?: string[];
  /** Clients (`ClientRow.id`) turned off for approving automatically on
   * their own page, whatever `autoApprove` says. */
  autoApproveOff?: string[];
  /** A session another program has is taken over for the person's own
   * message (on when unset), unless its agent is in one of the next two. */
  takeOver?: boolean;
  /** Idle minutes before a taken-over session is automatically handed back
   * (0 disables auto hand-back; defaults to 2 when unset). */
  autoReleaseMinutes?: number;
  /** Clients whose sessions are taken over, whatever `takeOver` says. */
  takeOverOn?: string[];
  /** Clients whose sessions are never taken over for a message. */
  takeOverOff?: string[];
  /** Display quota percentages as used or available; readings remain usedPercent. */
  quotaDisplay?: "consumed" | "remaining";
  /** A short name for the picture kept beside the settings file; none when it
   * is taken away. The picture's bytes never enter settings. */
  appBackgroundImage?: string | null;
  /** How see-through that picture is, from solid (0) to clear (1). */
  appBackgroundOpacity?: number;
  /** Colours that tell levels apart without relying on hue; off unless the
   * person turns it on. */
  colorblindMode?: "off" | "on";
  /** Additional Codex CLI homes whose signed-in accounts should be read. */
  codexHomes?: string[];
  /** Additional Claude Code CLAUDE_CONFIG_DIR folders whose signed-in accounts should be read. */
  claudeHomes?: string[];
  /** CLI settings files connected to Antigravity's account status callback. */
  antigravityCliSettings?: string[];
  appearance: "dark" | "light" | "system";
  language: string;
  clientHooks: boolean;
  /** Client ids whose approval hook goes in only once the user turns it on
   * (Copilot CLI's, which Copilot asks before its own rules); it goes in
   * while client hooks are on. */
  optInApprovals?: string[];
  geminiWindowAccess?: boolean;
  readCopilotQuota?: boolean;
  /** Allow the Bot's own macOS sign-in for its weekly meter. Off by default. */
  useGrokBotSignIn?: boolean;
  /** How far each agent's quota may be read, by agent id; one not named reads in full. */
  quotaReading?: Record<string, QuotaReadingLevel>;
  /** How often each clock reads on its own, by clock id (a provider's id, or
   * `claude.desktop`, `antigravity.usage`); either field left out keeps its
   * default. */
  quotaPace?: Record<string, Partial<QuotaPace>>;
  /** Which way each agent's quota is read, by the agent's id: "auto", or
   * one of its ways (`Provider.accountStatus.quotaSources`). */
  quotaSource?: Record<string, string>;
  /** The ways a vendor does not allow other programs, which the person
   * turned on: a switch's id to `true`. Saved by `set_agent_switch` alone. */
  agentSwitches?: Record<string, boolean>;
  /** The engine the person chose alone for an agent, by the agent's id; one
   * not named goes by its own order ("smart"). Saved by `set_agent_engine`
   * alone. */
  agentEngines?: Record<string, "desktop" | "ide" | "cli">;
  /** The names the person gave API profiles and what they merged
   * (`set_api_profile`). */
  apiProfiles?: {
    names?: Record<string, string>;
    merged?: Record<string, string>;
    /** Display-only agent marks for manually added, unused API balances. */
    hud?: Record<string, string>;
  };
  /** Whether an agent's several accounts show apart or as one row, by the
   * agent's id; apart where unset. */
  quotaAccounts?: Record<string, "apart" | "merged">;
  /** The route the person turned on for an agent, by agent id, with the
   * version of the notice they agreed to; only `set_agent_route` saves it. */
  agentRoutes?: Record<string, { route: string; notice: number }>;
  /** The relay hosts whose balance may be read with the key the client already sends them. */
  relayReading?: string[];
  /** The owner's prices per million tokens, by model as recorded (`model` or `model#route`). */
  customPrices?: Record<string, CustomPrice>;
  /** The owner's monthly subscription prices, by account id or provider id. */
  customPlanPrices?: Record<string, CustomPlanPrice>;
  /** By relay host: times the vendor's list price, when the relay has no price list. */
  relayMultipliers?: Record<string, number>;
  /** By local host: a model server (free) or a gateway to a paid API. */
  localKinds?: Record<string, "model" | "gateway">;
  approvalWaitMinutes?: ApprovalWaitMinutes;
  launchAtLogin: boolean;
  /** Keep Settings closed at launch and start directly in the background/tray. */
  silentStart?: boolean;
  animations: boolean;
  hudVisible: boolean;
  showMenuBarIcon?: boolean;
  hudTools?: boolean;
  /** Answer the Claude desktop app's questions on the HUD through Agent HUD's Claude Code plugin; on unless turned off. */
  claudeAnswers?: boolean;
  /** Agents message, start and read other sessions through Agent HUD's MCP tools; off unless turned on. */
  agentMessages?: boolean;
  /** Agents' messages go in as the user's own words, with no label. */
  agentMessagesAsUser?: boolean;
  /** Which agents' messages ask for a reply: none, those the sending agent says need one (the default), or every message but a reply. */
  agentMessagesReplies?: "never" | "whenNeeded" | "always";
  /** Before agentMessagesReplies: false was "always". Read only when that is unset. */
  agentMessagesRequireReply?: boolean;
  /** When an agent's message goes into a DeepSeek Harness or Antigravity turn in progress: only when the user asked the agent to (the default), when the agent judges it corrects that turn's work, or every message while a turn runs. */
  agentMessagesSteer?: "whenAsked" | "onOwn" | "always";
  /** Before agentMessagesSteer: true was "onOwn". Read only when that is unset. */
  agentMessagesSteerOnOwn?: boolean;
  /** Passes in a row with no word from the user before agents' messages stop; null for no limit. */
  agentMessagesLimit?: number | null;
  /** Folders agents may start sessions in beside each client's own, absolute or under ~; only the person adds them. */
  agentStartFolders?: string[];
  /** Messages may go into Claude Code sessions through Agent HUD's plugin; on unless turned off. */
  claudeMessages?: boolean;
  /** Messages may go into DeepSeek Harness sessions through Agent HUD's plugin; on unless turned off. */
  deepseekMessages?: boolean;
  guide?: GuideRecord;
}
/** What the guide knows of this copy, kept by the Settings window and the HUD. */
export interface GuideRecord {
  /** When this copy first ran with the guide; 0 for a copy older than it. */
  since: number;
  /** The last version whose guide was finished or closed; "" for none. */
  seen: string;
  /** The first-run step on screen; "" when no tour is open. */
  step: string;
  /** "done" once the Star invitation was taken or closed. */
  star: string;
}
