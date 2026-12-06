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
export type BrandWayState =
  "ready" | "absent" | "off" | "tooOld" | "otherOs" | "notOurs";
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
    | "cannotDo";
  /** The reason as a sentence, in English: its key in the catalogs. */
  words: string;
  degraded: boolean;
  passed: { engine: string; means: string; why: BrandWayState }[];
}
export interface BrandEngine {
  /** Its id in `Snapshot.clients`: its switch and its path go under it. */
  id: string;
  kind: "desktop" | "ide" | "cli";
  name: string;
  here: boolean;
  install: ClientInstall | null;
  /** The command a command line is run by ("claude"). */
  command: string | null;
}
export interface BrandSwitch {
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
  /** Whether a session Agent HUD starts for it now asks before it acts, by
   * the way a new session takes: "told" follows the setting `startsAsk`,
   * "always" asks whatever is set, "own" goes by the client's own settings;
   * null where Agent HUD starts none here. */
  startsAsk: "own" | "told" | "always" | null;
  fittings: BrandFitting[];
  /** The account readers whose readings are its quota. */
  quota: string[];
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
