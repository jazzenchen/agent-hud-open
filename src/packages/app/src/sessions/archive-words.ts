import type {
  ArchivedSession,
  SessionCame,
  SessionStanding,
} from "@agent-hud/protocol";
import { listSeparator } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { goesAlong } from "@agent-hud/hud/archive-along";

/** How many of the sessions archived along are named. */
const NAMED = 3;

/** The two ways to archive a session: in its own client too (`there`), with
 * what that waits for and what that client does besides, or in Agent HUD
 * alone. */
export interface ArchiveChoice {
  there: string;
  notes: string[];
  here: string;
}

/** What the person chooses between as they archive a session, by the
 * computer's word on it (`look`); null where there is nothing to choose, as
 * its client archives none. */
export function useArchiveChoice() {
  const t = useT();
  const { language } = useFormat();
  const named = (sessions: { title: string | null }[]) => {
    const names = sessions
      .slice(0, NAMED)
      .map(({ title }) => title || t("Untitled session"));
    const rest = sessions.length - names.length;
    if (rest > 0) names.push(t("+{{number}} more", { number: rest }));
    return names.join(listSeparator(language));
  };
  /** What it waits for before its client archives it. */
  const waits = ({ along, archiver: client, waitsFor }: SessionStanding) => {
    switch (along) {
      case "whenRunning":
        return waitsFor === "session"
          ? t("Archived there once another session is open in {{client}}", {
              client,
            })
          : t("{{client}} archives it too once open", { client });
      case "whenFree":
        switch (waitsFor) {
          case "codexApp":
            return t(
              "The Codex app has it open, archived there once it lets go",
            );
          case "codexCli":
            return t(
              "Codex has it open in a terminal, archived there once you exit it",
            );
          default:
            return t("{{client}} is using it, archived there once it lets go", {
              client,
            });
        }
      default:
        return null;
    }
  };
  return (look: SessionStanding | undefined): ArchiveChoice | null => {
    if (!look || !goesAlong(look.along)) return null;
    const notes = [
      waits(look),
      look.takes?.worktree
        ? t("Its worktree is deleted, unless it has uncommitted changes")
        : null,
      look.takes?.sessions.length
        ? t("Finished side sessions are archived too: {{names}}", {
            names: named(look.takes.sessions),
          })
        : null,
    ];
    return {
      there: t("Archive in {{client}} too", { client: look.archiver }),
      notes: notes.filter((note) => note !== null),
      here: t("Agent HUD only"),
    };
  };
}

/** Where a session is archived: in its own client, or why in Agent HUD alone. */
export function useInClient() {
  const t = useT();
  return (
    session: Pick<
      ArchivedSession,
      "archiver" | "inClient" | "said" | "restores"
    >,
  ) => {
    const { archiver: client, said } = session;
    switch (session.inClient) {
      case "archived":
        return session.restores
          ? t("Also archived in {{client}}", { client })
          : t("Archived in {{client}}, restore it there", { client });
      case "inUse":
        switch (said) {
          case "working":
            return t("Still working in {{client}}, archived there later", {
              client,
            });
          case "open":
            return t(
              "Pinned or on screen in {{client}}, archived there later",
              { client },
            );
          case "terminal":
            return t(
              "A command runs in its {{client}} terminal, archived there later",
              { client },
            );
          default:
            return t("{{client}} is using it, archived there later", {
              client,
            });
        }
      case "notRunning":
        return said === "noSession"
          ? t("No other session is open in {{client}}, archived there later", {
              client,
            })
          : t("{{client}} isn't running, archived there later", { client });
      case "waiting":
        return t("Waiting for {{client}}", { client });
      case "refused":
        switch (said) {
          case undefined:
            return t("{{client}} didn't archive it · Agent HUD only", {
              client,
            });
          case "unsaved":
            return t(
              "{{client}} didn't archive it, it may have unsaved changes · Agent HUD only",
              { client },
            );
          case "keepAwake":
            return t(
              "{{client}} didn't archive it, it is set to keep awake there · Agent HUD only",
              { client },
            );
          default:
            return t(
              "{{client}} didn't archive it: {{reason}} · Agent HUD only",
              { client, reason: said },
            );
        }
      case "no":
        return t("Archived in Agent HUD only");
    }
  };
}

/** Why its client has not archived a session, in the few words a row shows
 * for a moment as it leaves; none where it has, or cannot. */
export function useBecause() {
  const t = useT();
  return ({
    inClient,
    said,
  }: Pick<SessionStanding, "inClient" | "said">): string | undefined => {
    const codes: Record<string, () => string> = {
      working: () => t("Still working"),
      open: () => t("Pinned or on screen"),
      terminal: () => t("A command is running"),
      noSession: () => t("No other session open"),
      unsaved: () => t("May have unsaved changes"),
      keepAwake: () => t("Set to keep awake"),
    };
    const known = said && codes[said];
    if (known) return known();
    switch (inClient) {
      case "inUse":
        return t("In use");
      case "notRunning":
        return t("Not running");
      case "waiting":
        return t("Waiting for an answer");
      case "refused":
        return t("Not archived there");
      default:
        return undefined;
    }
  };
}

/** Why a session stayed archived in its own client. */
export function useNotRestored() {
  const t = useT();
  return ({
    archiver: client,
    why,
    said,
  }: SessionCame & { archiver: string }) => {
    if (why !== "notRunning")
      return t("{{client}} didn't restore it", { client });
    return said === "noSession"
      ? t("Open a session in {{client}} to restore it", { client })
      : t("Open {{client}} to restore it", { client });
  };
}
