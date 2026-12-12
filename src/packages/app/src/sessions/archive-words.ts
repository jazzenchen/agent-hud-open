import type { ArchivedSession, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { sessionClient } from "../lib/sessions";
import type { SessionArchive } from "../lib/use-archive";

/** What archiving a session will do, as its button says before the click:
 * whether the session's own client archives it too. */
export function useArchiveLabel(
  archive: Pick<SessionArchive, "along">,
  providers: Snapshot["providers"],
) {
  const t = useT();
  return (source: string) => {
    const client = sessionClient({ source }, providers);
    switch (archive.along(source)) {
      case undefined:
        return t("Archive");
      case "yes":
      case "whenFree":
        return t("Archive · {{client}} too", { client });
      case "whenRunning":
        return t("Archive · {{client}} once open", { client });
      case "needsPlugin":
      case "no":
        return t("Archive · Agent HUD only");
    }
  };
}

/** What became of an archived session in its own client. */
export function useInClient(providers: Snapshot["providers"]) {
  const t = useT();
  return (session: Pick<ArchivedSession, "source" | "inClient">) => {
    const client = sessionClient({ source: session.source }, providers);
    switch (session.inClient) {
      case "archived":
        return t("Also archived in {{client}}", { client });
      case "inUse":
        return t("{{client}} is using it, archived there later", { client });
      case "notRunning":
        return t("{{client}} isn't running, archived there later", { client });
      case "waiting":
        return t("Waiting for {{client}}", { client });
      case "refused":
        return t("{{client}} didn't archive it · Agent HUD only", { client });
      case "no":
        return t("Archived in Agent HUD only");
    }
  };
}
