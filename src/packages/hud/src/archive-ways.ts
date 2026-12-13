import type { ArchiveWays } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { goesAlong } from "./archive-along.ts";

/** What archiving a session does, in words, by the way its client is asked
 * (`wayIn`) or why it is not (`cannot`): for the menu of one session and for
 * a card of many. The engine has the same for a phone
 * (`session_actions/ways.rs`), and Web Remote in words of its own. */
export function archiveWays(t: Translate) {
  const waits = ({ along, waitsFor, archiver: client }: ArchiveWays) => {
    if (along === "whenRunning")
      return waitsFor === "session"
        ? t("Archived there once another session is open in {{client}}", {
            client,
          })
        : t("{{client}} isn't open, archived once it is", { client });
    if (along !== "whenFree") return null;
    switch (waitsFor) {
      case "codexApp":
        return t("The Codex app has it open, archived once it lets go");
      case "codexCli":
        return t("Codex has it open in a terminal, archived once you exit it");
      default:
        return t("{{client}} is using it, archived once it lets go", {
          client,
        });
    }
  };
  const by = ({ wayIn, archiver: client }: ArchiveWays, waiting: boolean) => {
    switch (wayIn) {
      case "claudeSession":
        return t(
          "The Claude app archives it, then lists it under its Archived",
        );
      case "codexServer":
        return t("No longer listed in the Codex app or command line");
      case "languageServer":
        return t(
          "Through Antigravity's local service, so it has to be open. Google doesn't support other apps using it",
        );
      // A server of its own, started for this alone.
      case "kimiWeb":
      case "qwenServer":
        return t(
          "Agent HUD starts {{client}} in the background for it, then closes it. No longer listed there",
          { client },
        );
      default:
        return waiting
          ? null
          : t("{{client}} archives it, and no longer lists it", { client });
    }
  };
  /** Why an agent does not archive a session, by its code (`Cannot`); null
   * for one nobody here knows. */
  const cannot = (code: string | null | undefined, client: string) => {
    switch (code) {
      case "noArchive":
        return t("This command line has no archive");
      case "appOnly":
        return t("Only its own app can archive it");
      case "needsKey":
        return t("It asks other apps for an API key");
      case "notYet":
        return t("Agent HUD can't do this for {{client}} yet", { client });
      case "needsUpdate":
        return t("Update {{client}} first, this version can't", { client });
      case "notInstalled":
        return t("{{client}}'s command line isn't on this computer", {
          client,
        });
      case "folderGone":
        return t("Its project folder is gone");
      case "turnedOff":
        return t("Turned off for {{client}} in Agent HUD's settings", {
          client,
        });
      default:
        return null;
    }
  };
  const whyNot = (ways: ArchiveWays) => {
    const client = ways.clientName ?? ways.archiver;
    if (ways.along === "needsPlugin")
      return t("{{client}} needs Agent HUD's plugin first", { client });
    return (
      cannot(ways.cannot, client) ??
      t("{{client}} can't be asked from here", { client })
    );
  };
  /** What its client does, or what that waits for; or why it does not. */
  const lines = (ways: ArchiveWays): string[] => {
    if (!goesAlong(ways.along)) return [whyNot(ways)];
    const waiting = waits(ways);
    return [waiting, by(ways, waiting !== null)].filter(
      (line) => line !== null,
    );
  };
  /** What stays as it was once it is archived in Agent HUD alone. */
  const stays = ({
    reopens,
    clientName,
  }: Pick<ArchiveWays, "reopens" | "clientName">) =>
    reopens
      ? t("Still opens with {{command}}", { command: reopens })
      : t("{{client}}'s own list stays as it is", {
          client: clientName ?? "",
        });
  const of = (client: string, line: string) =>
    t("{{client}}: {{line}}", { client, line });
  /** `words` of each client once, each named where the sessions are of
   * several. */
  const ofEach = <S extends ArchiveWays>(
    sessions: S[],
    words: (session: S) => string[],
  ): string[] => {
    const said = new Map<string, { client: string; lines: string[] }>();
    for (const session of sessions) {
      const client = goesAlong(session.along)
        ? session.archiver
        : (session.clientName ?? session.archiver);
      const lines = words(session);
      said.set(`${client}\n${lines.join("\n")}`, { client, lines });
    }
    const all = [...said.values()];
    if (all.length < 2) return all.flatMap(({ lines }) => lines);
    return all.map(({ client, lines }) =>
      // One that names its client needs no name before it.
      lines[0].includes(client) ? lines.join(" ") : of(client, lines.join(" ")),
    );
  };
  /** The same for several sessions: one line for all the lists, and how the
   * sessions of a client are opened that has a command for it. */
  const stayEach = (sessions: ArchiveWays[]): string[] => {
    const named = (one: ArchiveWays) => one.clientName ?? one.archiver;
    const clients = new Map(sessions.map((one) => [named(one), one]));
    if (clients.size < 2) return [...clients.values()].map(stays);
    const all = [...clients.entries()];
    const opened = all.filter(([, one]) => one.reopens);
    const lists = all.filter(([, one]) => !one.reopens);
    return [
      ...(lists.length > 1
        ? [t("Their own lists stay as they are")]
        : lists.map(([, one]) => stays(one))),
      ...opened.map(([client, one]) => of(client, stays(one))),
    ];
  };
  return { lines, stays, stayEach, ofEach, cannot };
}
