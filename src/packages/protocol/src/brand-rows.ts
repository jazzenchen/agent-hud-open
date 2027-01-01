// One agent as Settings → Agents lists it on this computer (agents `brand`,
// platform `brand::rows`): its engines with the install record's line for
// each, the way each thing goes now, its switches, and what Agent HUD puts
// into it.
import type { ClientInstall } from "./agent-rows.ts";

export type BrandCan =
  | "status"
  | "turnEnd"
  | "idle"
  | "start"
  | "answer"
  | "steer"
  | "stop"
  | "model"
  | "startModel";
export type BrandFitting = "hooks" | "plugin" | "observer" | "tools";
/** Which of an agent's engines Agent HUD uses: its own order, or one
 * kind alone (agents `brand::Choice`). */
export type EngineChoice = "smart" | "desktop" | "ide" | "cli";
export type BrandWayState =
  | "ready"
  | "absent"
  | "off"
  | "tooOld"
  /** The installed version of its engine does not offer this way. */
  | "unoffered"
  | "otherOs"
  | "notOurs";
/** Which way one thing goes now, or why it does not go. */
export interface BrandReceipt {
  engine: string | null;
  /** The way's id: "hooks", "plugin", "acp", … */
  means: string | null;
  reason:
    | "first"
    | "fellBack"
    | "stoodIn"
    | "off"
    | "nothingReady"
    | "notOurs"
    | "ownerUnknown"
    | "cannotDo"
    /** The only way is one the installed version of its app does not
     * offer. */
    | "unoffered"
    /** One engine alone is chosen, and it cannot do this. */
    | "chosenCannot"
    /** One engine alone is chosen, and the session belongs to another
     * whose sessions it cannot reach. */
    | "notChosen";
  /** The reason as a sentence, in English: its key in the catalogs. */
  words: string;
  degraded: boolean;
  passed: { engine: string; means: string; why: BrandWayState }[];
  /** The engine kind chosen alone for the agent, where one was and it
   * governed this (reading what sessions do never is). */
  chosen: "desktop" | "ide" | "cli" | null;
  /** The way it went is the person's alone, from Agent HUD's own window:
   * no agent can ask for it. */
  person: boolean;
}
export interface BrandEngine {
  /** Its id in `Snapshot.clients`: its switch and its path go under it. */
  id: string;
  /** Profile that owns hooks and HUD tools, shared by some engines. */
  source: string;
  kind: "desktop" | "ide" | "cli";
  name: string;
  here: boolean;
  install: ClientInstall | null;
  /** The command a command line is run by ("claude"). */
  command: string | null;
}
export interface BrandSwitch {
  /** Offered only where the desktop must be launched with a private address. */
  launchLabel?: string;
  id: string;
  name: string;
  /** What the vendor asks, in a line. */
  line: string;
  source: string | null;
  on: boolean;
}
export interface BrandRow {
  id: string;
  name: string;
  /** An engine of it is on this computer. */
  here: boolean;
  engines: BrandEngine[];
  /** The choices of engine it offers (`set_agent_engine`): empty where
   * fewer than two of its engines do anything; else "smart", then each
   * kind of engine in its order. */
  engineChoices: EngineChoice[];
  /** The engine the person chose: "smart" unless one alone is. */
  engineChoice: EngineChoice;
  abilities: {
    can: BrandCan;
    /** The engine whose session it is; null for a new session. */
    engine: string | null;
    /** For a session Agent HUD started itself, where that goes another way
     * than one started elsewhere (always true for a new session). */
    ours: boolean;
    receipt: BrandReceipt;
  }[];
  /** The ways its vendor does not allow other programs: off until turned
   * on here. */
  switches: BrandSwitch[];
  /** Its switch for messages from other agents, where its vendor's terms
   * limit them or do not say: on by default. */
  agents: BrandSwitch | null;
  /** Whether other agents may message it now. */
  takesAgents: boolean;
  /** How its own ACP server stands, where Agent HUD drives one for it: why
   * it cannot be driven now (Agent HUD's helper, or the server itself),
   * each in the app's language. Absent where it drives none. */
  acp?: { ready: boolean; helper: string | null; server: string | null };
  fittings: BrandFitting[];
  /** The account readers whose readings are its quota. */
  quota: string[];
  /** Whether this brand has any engine or quota integration supported on this OS. */
  supportedOnOs?: boolean;
  /** Set when this brand is supported on only one other OS (e.g. "macOS"). */
  onlyOs?: string | null;
}
/** What the check at launch found of each brand's fittings
 * (`native_launch_check`). */
export type LaunchFix = "install" | "update" | "enable";
/** One thing Agent HUD puts into a brand, as the check found it. */
export interface LaunchCheckRow {
  brand: string;
  name: string;
  fitting: BrandFitting;
  /** It was there, it went in now, it is from an older version, the
   * person turned it off, it could not go in, or it is in place but
   * running sessions cannot use it; `note` says why, in a sentence, for
   * the last four. */
  state: "there" | "added" | "older" | "off" | "failed" | "cut";
  note: string | null;
  /** The one thing that sets it right; null where nothing does. */
  fix: LaunchFix | null;
  /** What running sessions need once it is set right. */
  after: string | null;
}
export interface LaunchCheck {
  at: string;
  rows: LaunchCheckRow[];
  /** The one row each brand with something wrong shows on its page:
   * turned off before older before failed. */
  brands?: LaunchCheckRow[];
  /** After a fix: what running sessions need now. */
  after?: string;
}
