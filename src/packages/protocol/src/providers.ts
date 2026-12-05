// Agents, their signed-in accounts and their balances.
import type { QuotaReadingLevel } from "./settings.ts";

export interface Provider {
  id: string;
  name: string;
  detected: boolean;
  enabled: boolean;
  notice: string | null;
  sessions: number;
  /** From Core: what the client's calls in the last 24 hours used and cost at list prices, money by currency; null when it made none. */
  recent?: {
    tokens: number;
    costs: Record<string, number>;
    unpricedTokens: number;
  } | null;
  accountStatus?: {
    status: "loading" | "ready" | "error" | "unavailable";
    checkedAt: string | null;
    notice: string | null;
    /** Why a shown failure happened: the agent signed out (its own state),
     * the reading missed an answer, or anything else. */
    failure?: "signedOut" | "transient" | "failed" | null;
    failingSince?: string | null;
    /** The vendor's status page, only while a component this agent depends
     * on is not operational. */
    service?: {
      status:
        | "under_maintenance"
        | "degraded_performance"
        | "partial_outage"
        | "major_outage";
      components: string[];
      incident: string | null;
      page: string | null;
      checkedAt: string;
    } | null;
    configurableFields?: string[];
    configured?: boolean;
    /** A quota only the vendor's site shows, read with a sign-in the user
     * makes in Agent HUD's own window (`web_sign_in`): the provider that reads
     * it, and on which of its sites a session is kept. Never the session. */
    webSignIn?: {
      provider: string;
      sites: { host: string; name: string; signedIn: boolean }[];
    } | null;
    /** The events whose Agent HUD hook the agent skips until the user allows
     * it in the agent itself (Codex's hook review). */
    unreviewedHooks?: string[];
  };
  /** From Core: the quota reading levels Settings offers the agent, lowest
   * first, and the one it reads at (agents `quota_reading::choices`). Absent
   * where the setting would change nothing. */
  quotaReading?: { choices: QuotaReadingLevel[]; level: QuotaReadingLevel };
  /** From Core: the routes the person can turn on for the agent, where it
   * has any, and the one that is on (agents `access::route`). */
  route?: AgentRouteChoice;
  /** Finding an installed/configured client does not imply its data adapter is ported. */
  dataStatus?: "supported" | "account-only" | "detection-only";
  discovery?: {
    installed: boolean;
    configured: boolean;
    usage: boolean;
    /** Non-sensitive evidence categories; never tokens, config contents or personal paths. */
    evidence: string[];
  };
}
export interface AgentRouteChoice {
  choices: {
    id: string;
    name: string;
    recommended: boolean;
    summary: string;
  }[];
  /** The first route that is on, and every one: several can be. */
  on: string | null;
  onAll?: string[];
  /** Agreed to before their notice changed, so off: the first, and all. */
  outdated: string | null;
  outdatedAll?: string[];
}
/** What turning a route on says first (`agent_route_notice`). `version` is
 * what agreeing to it saves. A point's source is where it is from, where it
 * is not Agent HUD's own. */
export interface AgentRouteNotice {
  version: number;
  /** The command line the route runs and whether it is installed, looked
   * for at the time; null for a route that runs none. */
  program: AgentRouteProgram | null;
  parts: {
    heading: string;
    points: { text: string; source: { name: string; url: string } | null }[];
  }[];
}
/** What `agent_route_program` answers. Settings on this computer also gets
 * the install record's line for the program (platform `installs::Install`):
 * where it was found, or where Agent HUD looked. */
export interface AgentRouteProgram {
  name: string;
  found: boolean;
  /** Its vendor's install page. */
  install: string;
  /** The client whose command line this is, for `set_program_path`. */
  client?: string;
  path?: string | null;
  source?: "manual" | "path" | "folder" | "app" | "extension" | null;
  version?: string | null;
  /** Every place looked at, in order. */
  looked?: string[];
  /** The path the person set in Settings. It is the only one used, whatever
   * a check of it says, until they clear it. */
  written?: string | null;
  /** What a check of the set path found: a reminder. With the first three
   * nothing there can be run (`found` is false); with the rest it is run. */
  problemKind?:
    | "notFullPath"
    | "missing"
    | "folder"
    | "notProgram"
    | "otherProgram"
    | "noVersion"
    | "oldVersion"
    | "signedOut"
    | null;
  /** With `oldVersion`: the oldest version that works. */
  needs?: string | null;
  /** With a path set: what Agent HUD finds without it, never used in its
   * place. */
  elsewhere?: string | null;
  elsewhereSource?: AgentRouteProgram["source"];
}
/** One client as Settings lists it. A command line and a desktop app are
 * separate clients, so one agent's data (`agent`, a provider's id) can hold
 * several, each with its own switches; the agent's own id names the one left
 * over. Clients of one vendor share a `group`; `groupName` is empty for a
 * group of one. */
export interface ClientRow {
  id: string;
  agent: string;
  name: string;
  group: string;
  groupName: string;
  detected: boolean;
  enabled: boolean;
  /** What the client can do with Agent HUD: live status, requests answered
   * in the HUD, messages between agents, HUD tools. */
  features?: ("live" | "answer" | "talk" | "tools")[];
  /** From Core: why each feature it could have is closed, for its switch. */
  closedFeatures?: Partial<
    Record<"live" | "answer" | "talk" | "tools", string>
  >;
  /** What the client's calls went through in the last 30 days: the agent's
   * own sign-in, relays by address, other providers by route; null without
   * calls. */
  spends?: ClientSpends | null;
}
export interface ClientSpends {
  own: boolean;
  relays: string[];
  routes: string[];
}
export interface Account {
  id: string;
  /** A sampled CLI report, whose freshness follows checkedAt. */
  source?: "antigravity_cli";
  provider: string;
  label: string | null;
  plan: string | null;
  checkedAt: string | null;
  /** The last read failed or the client's last report is no longer fresh. */
  stale: boolean;
  /** From Core: the label, else "Account" and the id's end. */
  name?: string;
  /** From Core: the plan in the provider's tier names ("Ultra"). */
  planLabel?: string | null;
  /** From Core: included in the current account inventory. */
  current?: boolean;
  /** From Core: why the last read failed, from its client; shown in amber. */
  warning?: string | null;
  /** From Core: what the client said otherwise. */
  notice?: string | null;
  /** The clients whose sign-in read this account, by client id: more than
   * one when one account is signed in to in several and shown once. */
  readBy?: string[];
  /** Codex's earned usage resets, from the account's rate limits. */
  resetCredits?: ResetCredits | null;
}
export interface ResetCredits {
  availableCount: number;
  /** Earliest expiry first; a credit without a known expiry has none. */
  credits?: { id: string; expiresAt: string | null }[];
}
export interface BillingPeriod {
  from: string;
  to: string;
  hours: number;
  cost: { currency: string; amount: number } | null;
  burnRate: { currency: string; perDay: number } | null;
  runsOutAt: string | null;
  replyRate: {
    tokensPerSecond: number;
    calls: number;
    tokensOut: number;
    lowerBound?: boolean;
  } | null;
  consumed: { used: number; capacity: null; unit: "tokens" } | null;
  tokensPerHour: number | null;
  series: { timestamp: string; amount: number; currency: string }[];
  coverage: { complete: boolean; notice: string | null };
}
export interface BillingAccount {
  id: string;
  accountId?: string | null;
  vendor: string;
  label: string;
  amount: number;
  currency: string;
  planCredits?: number | null;
  rewardCredits?: number | null;
  resetAt?: string | null;
  notice: string | null;
  /** From Core (Open's AlertPolicy.balanceLevel): critical at or below zero or while the service refuses the balance, warning at or below its currency's line. */
  level?: "normal" | "warning" | "critical";
  metrics?: {
    periods: Partial<Record<"day" | "week" | "month", BillingPeriod>>;
  };
}
/** One end of one client in the install record (platform
 * `installs::Install`), as Settings on this computer gets it. */
export interface ClientInstall extends Omit<
  AgentRouteProgram,
  "name" | "install"
> {
  client: string;
  surface: "desktop" | "ide" | "cli";
  found: boolean;
}
export type AgentClientKind = "desktop" | "ide" | "cli";
/** A thing Agent HUD does with an agent (agents `provider::Can`). */
export type AgentCan =
  | "turnEnd"
  | "idle"
  | "start"
  | "answer"
  | "steer"
  | "model"
  | "startModel"
  | "read";
/** Why a channel was passed over (agents `provider::Now`). */
export type AgentChannelState =
  | "ready"
  | "absent"
  | "notAllowed"
  | "tooOld"
  | "otherOs"
  | "notEnabled"
  | "notOurs";
export interface AgentWay {
  client: AgentClientKind;
  /** The channel's id (agents `provider::Means`): "hooks", "acp", … */
  channel: string;
}
/** Which channel one thing goes through now, or why it does not go (agents
 * `provider::Receipt`). */
export interface AgentReceipt {
  took: AgentWay | null;
  reason:
    | "first"
    | "fellBack"
    | "stoodIn"
    | "ownerLeftOut"
    | "sideLeftOut"
    | "notAllowed"
    | "notEnabled"
    | "nothingReady"
    | "notOurs"
    | "ownerUnknown"
    | "cannotDo";
  degraded: boolean;
  passed: { way: AgentWay; why: AgentChannelState }[];
}
/** One agent as Settings → Agents lists it (`agent_rows`; platform
 * `provider_rows::Row`): its clients with what was found of each, and what
 * Agent HUD does with it now. Only Settings on this computer gets it. */
export interface AgentRow {
  id: string;
  name: string;
  group: string;
  groupName: string;
  /** The side a new session tries first, by the agent's own order. */
  smart: "desktop" | "cli";
  /** A client here takes a message. */
  talks: boolean;
  /** A client here takes one while its session is idle. */
  wakes: boolean;
  clients: {
    /** The client's id in `Snapshot.clients`, which its switches use. */
    id: string;
    kind: AgentClientKind;
    name: string;
    here: boolean;
    install: ClientInstall | null;
    pathSettable: boolean;
    /** The command a command line is run by ("agy"). */
    command: string | null;
    /** Its vendor's page on installing it, where Agent HUD names one. */
    installPage: string | null;
    /** The version a channel of it needs, where it is older or unknown. */
    needsVersion: string | null;
  }[];
  abilities: {
    can: AgentCan;
    /** The client the session belongs to; null for a new session. */
    owner: AgentClientKind | null;
    /** For a session Agent HUD started itself, where that goes another way. */
    ours: boolean;
    receipt: AgentReceipt;
  }[];
}
