/* What Agent HUD can do with one agent on this computer, at the top of its
 * Messages page: what works now, what works once a switch below is on, and
 * what it does not support here, each with why on hover. Read from the
 * brand's abilities and the way each takes now; a thing is counted once,
 * by the best way any engine has for it. */
import type {
  BrandCan,
  BrandReceipt,
  BrandRow,
  EngineChoice,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import type { ReactNode } from "react";
import { ToggleRight, User } from "lucide-react";
import { Unavailable } from "../SettingsControls";

/** The things a person would ask of an agent, in the order they come up. */
const CANS: BrandCan[] = [
  "status",
  "answer",
  "idle",
  "turnEnd",
  "steer",
  "stop",
  "start",
  "model",
  "startModel",
];

/** Where its switches are on the page: a chip that needs one leads there. */
export const SWITCHES = "brand-switches";

export function canName(t: Translate, can: BrandCan) {
  return {
    status: t("Show what its sessions are doing"),
    start: t("Start a session"),
    idle: t("Message a session"),
    turnEnd: t("Message a session when its turn ends"),
    answer: t("Answer approvals"),
    steer: t("Message a turn in progress"),
    stop: t("Stop a turn"),
    model: t("Choose the model for a message"),
    startModel: t("Choose the model for a new session"),
  }[can];
}

/** An engine choice in a word or two. */
export function choiceName(t: Translate, choice: EngineChoice) {
  return {
    smart: t("Automatic"),
    desktop: t("Desktop app"),
    ide: t("IDE"),
    cli: t("Command line"),
  }[choice];
}

/** A thing the chosen engine has no way for, or a session that belongs to
 * an engine not chosen: so with this choice, not for good. */
function notChosen(receipt: BrandReceipt) {
  return (
    receipt.reason === "chosenCannot" ||
    receipt.reason === "notChosen" ||
    // Any refusal under a chosen engine, as when it is not installed.
    (receipt.chosen !== null && receipt.chosen !== undefined && !receipt.means)
  );
}

/** Why a thing does not go, in a line. */
function why(t: Translate, agent: string, receipt: BrandReceipt | null) {
  // A way the installed app no longer has, chosen alone or the only one.
  if (receipt?.reason === "unoffered")
    return t("This version of the app does not offer it");
  if (receipt && notChosen(receipt))
    return receipt.passed.some((one) => one.why === "absent")
      ? t("The engine chosen above is not on this computer.")
      : t("Not with the engine chosen above.");
  const passed = (state: string) =>
    receipt?.passed.some((one) => one.why === state);
  if (receipt?.reason === "nothingReady") {
    if (passed("tooOld")) return t("Needs a newer version");
    if (passed("absent")) return t("Needs an app that is not installed");
    if (passed("otherOs")) return t("Not on this system");
  }
  return t("{{agent}} has no way for this that Agent HUD can use.", {
    agent,
  });
}

type State = "go" | "live" | "switch" | "chosen" | "no";

/** Each thing the agent has, by the best way any engine has for it. */
export function abilityStates(row: BrandRow) {
  return CANS.map((can) => {
    // The generic delivery routes cannot promise controls for every Codex
    // session. A live writer can expose both even with Desktop pinned.
    if (row.id === "codex" && (can === "steer" || can === "stop")) {
      const sharing = row.switches.find(
        (one) => one.id === "codex.sharedAppServer",
      );
      if (
        sharing?.on ||
        row.engines.some((engine) => engine.kind === "cli" && engine.here)
      )
        return { can, state: "live" as const, person: true, receipt: null };
      if (sharing)
        return { can, state: "switch" as const, person: true, receipt: null };
    }
    const ways = row.abilities.filter((one) => one.can === can);
    const state: State = ways.some((one) => one.receipt.means)
      ? "go"
      : ways.some((one) => one.receipt.reason === "off")
        ? "switch"
        : ways.some((one) => notChosen(one.receipt))
          ? "chosen"
          : "no";
    // The receipt that says why: the one behind the state shown.
    const behind =
      state === "chosen"
        ? ways.find((one) => notChosen(one.receipt))
        : state === "switch"
          ? ways.find((one) => one.receipt.reason === "off")
          : ways[0];
    // Done only by the person, where every way that goes is theirs alone.
    const going = ways.filter((one) => one.receipt.means);
    const person = state === "go" && going.every((one) => one.receipt.person);
    return { can, state, person, receipt: behind?.receipt ?? null };
  });
}

/** Lead the eye to the switches below, for a moment. */
function showSwitches() {
  const place = document.querySelector<HTMLElement>(
    `[data-guide="${SWITCHES}"]`,
  );
  if (!place) return;
  place.scrollIntoView({ behavior: "smooth", block: "center" });
  place.classList.remove("is-flash");
  void place.offsetWidth;
  place.classList.add("is-flash");
  setTimeout(() => place.classList.remove("is-flash"), 1600);
}

export function BrandAbilities({
  t,
  row,
  more,
}: {
  t: Translate;
  row: BrandRow;
  /** A last line of the card: what Agent HUD added, while all is in place. */
  more?: ReactNode;
}) {
  const all = abilityStates(row);
  const line = (state: State, label: string) => {
    const these = all.filter((one) => one.state === state);
    if (!these.length) return null;
    return (
      <div className="brand-can-line">
        <span className="brand-can-label">{label}</span>
        <span className="brand-cans">
          {these.map(({ can, receipt, person }) =>
            state === "go" ? (
              person ? (
                <Unavailable
                  key={can}
                  reason={t(
                    "Only you can do this, from Agent HUD's own window; other agents cannot.",
                  )}
                >
                  <span className="brand-can is-go">
                    <User size={12} aria-hidden />
                    {canName(t, can)}
                  </span>
                </Unavailable>
              ) : (
                <span key={can} className="brand-can is-go">
                  {canName(t, can)}
                </span>
              )
            ) : state === "live" ? (
              <Unavailable
                key={can}
                reason={t(
                  "Only for turns running on the shared app-server or controlled by Agent HUD.",
                )}
              >
                <span className="brand-can is-chosen">
                  <User size={12} aria-hidden />
                  {canName(t, can)}
                </span>
              </Unavailable>
            ) : state === "switch" ? (
              <button
                key={can}
                type="button"
                className="brand-can is-switch"
                onClick={showSwitches}
              >
                <ToggleRight size={12} aria-hidden />
                {canName(t, can)}
              </button>
            ) : (
              <Unavailable key={can} reason={why(t, row.name, receipt)}>
                <span className={`brand-can is-${state}`}>
                  {canName(t, can)}
                </span>
              </Unavailable>
            ),
          )}
        </span>
      </div>
    );
  };
  return (
    <div className="settings-card brand-abilities">
      {line("go", t("Enabled"))}
      {line("live", t("Some sessions"))}
      {line("switch", t("Needs enabling"))}
      {line("chosen", t("Works with another engine"))}
      {line("no", t("Not supported"))}
      {more}
    </div>
  );
}
