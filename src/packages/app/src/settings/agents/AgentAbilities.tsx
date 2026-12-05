/* "What it can do now": each thing Agent HUD does with one agent, the
 * channel it goes through here, and why where it does not go. Read from the
 * agent's description with what is installed, allowed and new enough on
 * this computer (`agent_rows`), not from what runs this minute. */
import type {
  AgentCan,
  AgentClientKind,
  AgentReceipt,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { Pill, Row, Section } from "../SettingsPrimitives";
import type { AgentItem } from "./agent-rows";

type Ability = AgentItem["abilities"][number];

function canName(t: Translate, can: AgentCan) {
  return {
    start: t("Start a session"),
    idle: t("Message a session"),
    turnEnd: t("Message a session when its turn ends"),
    answer: t("Answer approvals"),
    steer: t("Message a turn in progress"),
    model: t("Choose the model for a message"),
    startModel: t("Choose the model for a new session"),
    read: t("Read sessions and usage"),
  }[can];
}

function kindName(t: Translate, kind: AgentClientKind) {
  return kind === "desktop"
    ? t("Desktop app")
    : kind === "ide"
      ? t("IDE")
      : t("Command line");
}

/** A channel's name, by its id (agents `provider::Means`). */
export function channelName(t: Translate, channel: string) {
  const names: Record<string, string> = {
    hooks: t("Hooks"),
    plugin: t("Agent HUD plugin"),
    observer: t("Agent HUD observer"),
    desktopApp: t("Desktop app"),
    daemon: t("Background service"),
    terminal: t("Open terminal"),
    queue: t("Its own queue"),
    ownServer: t("Agent HUD's own server"),
    kap: t("KAP server"),
    acp: t("ACP server"),
    languageServer: t("Local language server"),
    run: t("Command-line run"),
    files: t("Session records"),
  };
  return names[channel] ?? channel;
}

/** Why a thing does not go, or went another way than the first. */
function note(t: Translate, receipt: AgentReceipt) {
  const why = (state: string) =>
    receipt.passed.some((passed) => passed.why === state);
  switch (receipt.reason) {
    case "fellBack":
      // Passed over only because the session is not one Agent HUD started:
      // the line for those sessions says so.
      if (receipt.passed.every((passed) => passed.why === "notOurs"))
        return undefined;
      return why("tooOld")
        ? t("The first way needs a newer version")
        : why("notAllowed")
          ? t("The first way is not turned on")
          : t("The first way is not available here");
    case "stoodIn":
      return t("Another app of this agent handles it");
    case "notAllowed":
      return t("Turn on its route first");
    case "notEnabled":
      return t("Not built into Agent HUD yet");
    case "notOurs":
      return t("Only in sessions Agent HUD started");
    case "nothingReady":
      return why("tooOld")
        ? t("Needs a newer version")
        : why("absent")
          ? t("Needs an app that is not installed")
          : t("Not available on this system");
    case "cannotDo":
      return t("This agent has no way to do this");
    default:
      return undefined;
  }
}

/** One line for each thing where every client's sessions go the same way,
 * else a line for each client. */
function lines(all: Ability[]): Ability[] {
  // A message is one line for each client: into its idle session where
  // that goes, else when its turn ends.
  const goes = (can: Ability["can"], owner: Ability["owner"]) =>
    all.some(
      (one) => one.can === can && one.owner === owner && one.receipt.took,
    );
  const abilities = all.filter((ability) =>
    ability.can === "turnEnd"
      ? !goes("idle", ability.owner)
      : ability.can === "idle"
        ? goes("idle", ability.owner)
        : true,
  );
  const order = [...new Set(abilities.map((ability) => ability.can))];
  const owners = new Set(all.map((ability) => ability.owner).filter(Boolean))
    .size;
  return order.flatMap((can) => {
    const of = abilities.filter((ability) => ability.can === can);
    const key = (ability: Ability) =>
      `${ability.receipt.took?.channel}:${ability.receipt.reason}:${ability.ours}`;
    // One line where every client's sessions go the same way.
    return of.length >= owners && of.every((one) => key(one) === key(of[0]))
      ? [{ ...of[0], owner: null }]
      : of;
  });
}

/** How many of the things listed for `item` do not go now. */
export function unavailable(item: AgentItem) {
  return lines(item.abilities).filter((one) => !one.receipt.took).length;
}

export function AgentAbilities({ t, item }: { t: Translate; item: AgentItem }) {
  const shown = lines(item.abilities);
  if (!shown.length) return null;
  return (
    <Section
      title={t("What it can do now")}
      footer={t(
        "By what is installed, turned on and new enough here, not by what is running now.",
      )}
    >
      {shown.map((ability) => {
        const took = ability.receipt.took;
        const what = canName(t, ability.can);
        const name = ability.ours
          ? t("{{what}}, in sessions Agent HUD started", { what })
          : what;
        return (
          <Row
            key={`${ability.can}:${ability.owner}:${ability.ours}`}
            title={
              ability.owner
                ? t("{{what}} ({{app}})", {
                    what: name,
                    app: kindName(t, ability.owner),
                  })
                : name
            }
            subtitle={note(t, ability.receipt)}
            muted={!took}
          >
            {took ? (
              <Pill tone="green">{channelName(t, took.channel)}</Pill>
            ) : (
              <Pill>{t("Not available")}</Pill>
            )}
          </Row>
        );
      })}
    </Section>
  );
}
