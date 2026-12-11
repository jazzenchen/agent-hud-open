// Agents, their signed-in accounts and their balances.
import type { EngineChoice } from "./brand-rows.ts";
import type { QuotaPace, QuotaReadingLevel } from "./settings.ts";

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
    /** The ways this agent's quota is read, where its reading is split
     * into several the person can choose between, and what each came to in
     * the last reading. Absent for an agent read one way. */
    quotaSources?: {
      /** What is saved: "auto", an engine's id (as `engineChoice`), or the
       * id of a way an earlier build saved alone. */
      choice: string;
      choices: string[];
      /** The choice by engine, as on the Messages page: "smart", then each
       * engine its ways read through; empty where they reach fewer than two.
       * Saved with set_setting `quotaSource` {[provider]: choice}. */
      engineChoices: EngineChoice[];
      /** "smart" unless one engine alone is chosen. Where it reads nothing,
       * the provider's failure reason names the choice. */
      engineChoice: EngineChoice;
      ways: QuotaWay[];
    };
    /** Whether its several accounts show apart or as one row. */
    quotaAccounts?: "apart" | "merged";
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
  /** From Core: the clock of the way it is read through now, one way at a
   * time (agents `pace::clock_of`), with the pace it reads at and its
   * default. Absent where it has no reader. */
  quotaPace?: (QuotaPace & { id: string; default: QuotaPace })[];
  /** From Core: the routes the person can turn on for the agent, where it
   * has any, and the one that is on (agents `access::route`). */
  route?: AgentRouteChoice;
  /** The third-party APIs this agent goes through, as sources of its quota. */
  thirdPartyApis?: ThirdPartyApi[];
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
/** Where a quota, a balance or an account was read from. */
export interface QuotaOrigin {
  id: string;
  kind:
    | "desktopSignIn"
    | "clientAsks"
    | "clientRecord"
    | "credentialsFile"
    | "savedKey"
    | "webSignIn"
    | "thirdPartyApi";
  /** The client whose it is, by its id in Settings; null for none. */
  client: string | null;
  /** In the app's language. */
  name: string;
}
/** One way an agent's quota is read, and what it came to last. */
export interface QuotaWay extends QuotaOrigin {
  /** The lowest quota reading level that allows it, and whether the level
   * set now does. */
  level: QuotaReadingLevel;
  allowed: boolean;
  state: "read" | "unread" | "notAllowed" | "notAsked" | null;
  failure: "signedOut" | "transient" | "failed" | null;
  /** Why it read nothing, in the app's language. */
  reason: string | null;
  accounts: string[];
  windows: number;
  /** The engines whose sign-in or record it reads, which a choice of
   * engine reads it for; empty for another program's. */
  engines: ("desktop" | "ide" | "cli")[];
}
/** Another company's API or a relay an agent is set up to call, as a source
 * of its quota. */
export interface ThirdPartyApi {
  id: string;
  kind: "thirdPartyApi";
  name: string;
  host?: string | null;
  client: string | null;
  state: "read" | "needsConsent" | "noBalance" | "unread";
  reason: string | null;
  balance: { label: string; amount: number; currency: string } | null;
  /** The agent whose own block shows its numbers, where it is another
   * agent's API. */
  shownUnder?: string | null;
  /** For another agent's API (`shownUnder`): the account whose figures
   * `balance` holds, which is the signed-in account the key's profile was
   * merged into (`merged`) or the key's own; and the name the person knows
   * it by. */
  accountId?: string;
  profile?: string | null;
  merged?: boolean;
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
  /** Other copies of the command line found, after the one used. */
  also?: string[];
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
  /** Usage rows the agent's own service reported, when it has no local token ledger. */
  usageDetail?: {
    records: {
      at: string;
      title: string;
      source: string | null;
      model: string | null;
      percent: number | null;
      amount: number | null;
    }[];
  } | null;
  /** The clients whose sign-in read this account, by client id: more than
   * one when one account is signed in to in several and shown once. */
  readBy?: string[];
  /** The way this account's numbers were read by, and the other ways that
   * read the same account, where its reader says. */
  readFrom?: QuotaOrigin;
  alsoReadFrom?: QuotaOrigin[];
  /** The one row an agent's accounts are shown as, and the accounts in it. */
  merged?: boolean;
  accounts?: string[];
  /** On an account shown within a merged row: that row's id. */
  mergedInto?: string;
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
  /** TeleAgent 风格的积分明细：分组总量/剩余量/占比、近期日均消耗与每日消耗记录。 */
  pointsDetail?: {
    groups: {
      total: number | null;
      remaining: number | null;
      /** 占总量的剩余百分比（0–100）。 */
      percent: number | null;
      grant: {
        name: string;
        points: number | null;
        /** 距离过期的完整天数，0 表示今天过期。 */
        expireDays: number | null;
      } | null;
    }[];
    /** 近期日均消耗。 */
    spent?: { perDay: number | null; days: number } | null;
    /** 近期每日消耗记录（按日期升序，含无消耗日）。 */
    days?: { date: string; points: number }[] | null;
  } | null;
  resetAt?: string | null;
  notice: string | null;
  /** From Core (Open's AlertPolicy.balanceLevel): critical at or below zero or while the service refuses the balance, warning at or below its currency's line. */
  level?: "normal" | "warning" | "critical";
  metrics?: {
    periods: Partial<Record<"day" | "week" | "month", BillingPeriod>>;
  };
}
