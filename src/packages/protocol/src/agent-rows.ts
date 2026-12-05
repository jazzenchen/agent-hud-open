// One agent as Settings → Agents lists it on this computer: its clients with
// the install record's line for each, and what Agent HUD does with it now.
import type { AgentRouteProgram } from "./providers.ts";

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
  /** How its own ACP server stands, where Agent HUD drives one for it: why
   * it cannot be driven now (Agent HUD's helper, or the server itself),
   * each in the app's language. Null where the app has not said. */
  acp?: {
    ready: boolean;
    helper: string | null;
    server: string | null;
  } | null;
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
