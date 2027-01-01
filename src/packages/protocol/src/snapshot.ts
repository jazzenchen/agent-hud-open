import type { ApiProfile } from "./api-profiles.ts";
// What Core broadcasts, and the methods it answers.
import type {
  Account,
  BillingAccount,
  ClientRow,
  Provider,
} from "./providers.ts";
import type { RelaySource } from "./prices-relays.ts";
import type { Quota } from "./quota.ts";
import type {
  Approval,
  ClientHooksStatus,
  IslandEvent,
  RequestDelivery,
} from "./requests.ts";
import type { Session } from "./session.ts";
import type { AppSettings, SourcePreferences } from "./settings.ts";

export type Page =
  | "overview"
  | "sessions"
  | "usage"
  | "agents"
  | "requests"
  | "settings"
  | "migration";
/**
 * How far the usage ledger has been read. `kind` is set while the ledger is
 * read through: "first" for a ledger with no logs yet, "reindex" for one
 * read under another data version (the release whose reading rules it holds,
 * such as "0.6.0"). Bytes count every listed log, decoded text for
 * compressed logs.
 */
export interface IndexingStatus {
  startedAtMs?: number | null;
  lastDurationMs?: number | null;
  recentRead?: { agent: string; title?: string | null } | null;
  complete: boolean;
  pending: number;
  kind?: "first" | "reindex" | null;
  dataVersion?: string;
  bytesDone?: number;
  bytesTotal?: number;
  /**
   * While a run reads: when the oldest log was last written, as far back as
   * the history goes. Null outside a run.
   */
  oldestLogAt?: string | null;
  /**
   * While a run reads: the newest last write among the logs not yet read.
   * Every log written after it has been read; logs are read newest first, so
   * it moves back toward `oldestLogAt`. Null outside a run and once none is
   * left.
   */
  readBackTo?: string | null;
}
export interface TokenTotals {
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite: number;
  reasoning: number;
  total: number;
  usd: number | null;
  cny: number | null;
}
export interface TimelinePoint {
  timestamp: string;
  input: number;
  output: number;
  cache: number;
  tokens: number;
}
export interface Capability {
  id: string;
  title: string;
  status: "migrated" | "native" | "blocked" | "planned";
  detail: string;
}
/** Acquisition status belongs to the selected native adapter, not the UI. */
export interface PlatformCapabilities {
  os: "macos" | "windows" | "linux";
  validation: "macos-live-verified" | "unverified";
  clientDiscovery: "implemented";
  portableAccountReaders: Record<
    "claude" | "codex" | "cursor" | "deepseek",
    "live-verified" | "unverified"
  >;
  antigravityLocalService: "live-verified" | "unverified" | "unsupported";
  legacyMacHistory: boolean;
  scripts: "build-time-embedded";
}
export interface Snapshot {
  /** The interface language Core resolved from the Language setting and the
   * system's preferred language, as a code ("en", "zh-Hans", "ja" …); Core
   * writes its own text in it. Cores before 0.7 wrote "zh". */
  language?: string;
  status?: { paused?: boolean };
  sourcePreferences?: Record<string, SourcePreferences>;
  /** Registered custom agent icons (custom-<slug> -> validated PNG/WebP data URL). */
  customAgentIcons?: Record<string, string>;
  islandEvents?: { revision: number; items: IslandEvent[] };
  schemaVersion: 1;
  /** The local development bridge can restart Core while the page stays open. */
  engineGeneration?: number;
  generatedAt: string;
  /** The providers the person asked to read again (Refresh) that are not
   * read yet; the panel's refresh turns until none is left. */
  accountsAsking?: string[];
  /** Changes when the persisted usage facts or canonical selection change. */
  statisticsRevision?: number;
  /** Changes when session facts, canonical selection or rolling scope membership change. */
  sessionsRevision?: number;
  /** The archived sessions: how many, whether a client is
   * still to be told of one, and a number that changes with them. */
  archived?: { total: number; untold: boolean; revision: number };
  /** The broadcast contains HUD-relevant sessions; history is queried separately. */
  sessionScope?: "recent";
  /** Unread history stays incomplete even while a failed read is paused. */
  indexing?: IndexingStatus;
  mode: "live" | "demo";
  connection: {
    status: "connected" | "disconnected" | "loading";
    platform: string;
    message: string | null;
    platformCapabilities?: PlatformCapabilities;
    clientHooks?: ClientHooksStatus;
    system?: {
      platform: string;
      launchAtLogin: {
        supported: boolean;
        enabled: boolean;
        status: "enabled" | "disabled" | "requires-approval" | "unavailable";
        notice: string | null;
      };
    };
    localTools?: {
      supported: boolean;
      enabled: boolean;
      listening: boolean;
      notice: string | null;
    };
  };
  totals: TokenTotals;
  quotas: Quota[];
  sessions: Session[];
  /** Latest retained report time (Unix ms) by registered custom agent ID. */
  customAgentReports?: Record<string, number>;
  timeline: TimelinePoint[];
  providers: Provider[];
  /** From Core: every client, in the agents' order (`ClientRow`). */
  clients?: ClientRow[];
  accounts?: Account[];
  approvals: Approval[];
  /** Native client receipts; queue acceptance alone is not delivery confirmation. */
  requestDeliveries?: RequestDelivery[];
  settings: AppSettings;
  capabilities: Capability[];
  billing: BillingAccount[];
  /** From Core: the relays the clients are configured with, for consent in Settings. */
  relays?: RelaySource[];
  /** Every balance read with a key and every relay, as the profiles the
   * person names and merges. */
  apis?: ApiProfile[];
}
export type NativeMethod =
  | "snapshot"
  | "price_list"
  | "statistics"
  | "quota_history"
  | "plan_value"
  | "sessions"
  | "refresh"
  | "reindex"
  | "coordinator_owner"
  | "set_setting"
  /** The picture behind the app's windows, kept as a file beside settings:
   * `{image}` with a JPEG data URI to replace it, `{}` to take it away. */
  | "set_background_image"
  | "clear_background_image"
  /** Reads the kept picture back as `{image}` for the windows that draw it. */
  | "background_image"
  | "antigravity_cli_status"
  | "agent_route_notice"
  | "agent_route_program"
  | "set_agent_route"
  | "set_program_path"
  | "client_installs"
  | "agent_rows"
  | "custom_agents"
  | "custom_bridge"
  | "standard_plugins"
  | "brand_rows"
  | "open_shared_codex"
  | "set_agent_switch"
  | "set_agent_engine"
  | "set_api_profile"
  | "set_provider"
  | "answer_request"
  | "session_detail"
  /** What the person does with sessions: `{action, sessions}`, with `archive`,
   * `restore`, `take`, `release` or `look`, or `{action: "list"}`. */
  | "session_action"
  | "open_session"
  | "open_client"
  | "open_link"
  | "open_native"
  | "toggle_hud"
  | "extension"
  | "phone_share"
  | "set_credentials"
  | "remove_credentials"
  | "add_relay_source"
  | "set_relay_kind"
  | "remove_relay_source"
  | "web_sign_out";
