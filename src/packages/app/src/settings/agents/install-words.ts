// The words for one end of a client on this computer: where it was found,
// and what a check of a path the person set says. A set path is the one
// used whatever the check says, so its words are a reminder.
import type { ClientInstall } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import type { AgentClient } from "./agent-rows";

/** What a client's end is called in a sentence: its command where it is a
 * command line with one, else its name. */
export function programName(client: Pick<AgentClient, "command" | "name">) {
  return client.command ?? client.name;
}

/** Where a found path came from, in a few words; none where that says
 * nothing (its own folder, the app itself). */
export function sourceWords(t: Translate, install: ClientInstall) {
  switch (install.source) {
    case "manual":
      return t("Path you set");
    case "path":
      return t("From PATH");
    case "app":
      return install.surface === "cli" ? t("Comes with the desktop app") : null;
    case "extension":
      return t("Comes with an editor extension");
    default:
      return null;
  }
}

/** A Windows path with one kind of slash, as Explorer writes it. */
export function shownPath(path: string | null | undefined) {
  return path && /^[A-Za-z]:\\/.test(path) ? path.replaceAll("/", "\\") : path;
}

/** A client's line under its name: its path, version and where it came
 * from, or that nothing of it was found. */
export function installLine(t: Translate, client: AgentClient) {
  const install = client.install;
  if (!install) return client.here ? t("Seen by its sessions") : t("Not found");
  if (!install.found)
    return install.written
      ? t("Nothing to run at the path you set")
      : client.here
        ? t("Program not found. Seen by its sessions")
        : t("Not found");
  return [shownPath(install.path), install.version, sourceWords(t, install)]
    .filter(Boolean)
    .join(" · ");
}

/** What a check of the path the person set found; null when it found
 * nothing to say. */
export function pathProblem(
  t: Translate,
  install: Pick<ClientInstall, "problemKind" | "written" | "version" | "needs">,
  program: string,
) {
  const values = { path: install.written ?? "", program };
  switch (install.problemKind) {
    case "notFullPath":
      return t(
        "{{path}} is not a full path. Write the whole path to the program.",
        values,
      );
    case "missing":
      return t("Nothing is at {{path}}.", values);
    case "folder":
      return t(
        "{{path}} is a folder. Write the path to the program inside it.",
        values,
      );
    case "notProgram":
      return t("{{path}} is not a program this computer can run.", values);
    case "otherProgram":
      return t(
        "{{path}} opens the Antigravity IDE. It is not the {{program}} command line.",
        values,
      );
    case "noVersion":
      return t(
        "{{path}} did not answer --version, so it may not be {{program}}.",
        values,
      );
    case "oldVersion":
      return t(
        "This is {{program}} {{version}}. Agent HUD needs {{needs}} or later. Update it, then choose Check again.",
        { program, version: install.version ?? "", needs: install.needs ?? "" },
      );
    case "signedOut":
      return t(
        "{{program}} is not signed in. Sign in with it in a terminal, then choose Check again.",
        values,
      );
    default:
      return null;
  }
}

/** Whether a reminder is about the path the person set, not about the
 * program found there. */
export function aboutPath(install: Pick<ClientInstall, "problemKind">) {
  return (
    Boolean(install.problemKind) &&
    install.problemKind !== "oldVersion" &&
    install.problemKind !== "signedOut"
  );
}
