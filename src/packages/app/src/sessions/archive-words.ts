import type {
  ArchivedSession,
  SessionCame,
  SessionStanding,
} from "@agent-hud/protocol";
import { listSeparator } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { goesAlong, waits } from "@agent-hud/hud/archive-along";
import { archiveWays } from "@agent-hud/hud/archive-ways";

/** How many of the sessions archived along are named. */
const NAMED = 3;

/** One way to archive a session: what it is called, and what it does or why
 * it cannot be chosen. */
export interface ArchiveWay {
  label: string;
  lines: string[];
  state: WayState;
}
/** Whether a way can be chosen: it can and is done at once, it can and waits
 * for something first, the computer is still being asked, or it cannot. Each
 * looks different before a word is read (`ArchiveMenu`). */
export type WayState = "now" | "waits" | "asking" | "cannot";

/** The two ways to archive a session, in its own client too and in Agent HUD
 * alone, each with what it does. `look` is the computer's word on it:
 * undefined while it is asked, null where it did not answer. */
export function useArchiveChoice() {
  const t = useT();
  const { language } = useFormat();
  const ways = archiveWays(t);
  const named = (sessions: { title: string | null }[]) => {
    const names = sessions
      .slice(0, NAMED)
      .map(({ title }) => title || t("Untitled session"));
    const rest = sessions.length - names.length;
    if (rest > 0) names.push(t("+{{number}} more", { number: rest }));
    return names.join(listSeparator(language));
  };
  const besides = ({ takes }: SessionStanding) => [
    ...(takes?.worktree
      ? [t("Its worktree is deleted, unless it has uncommitted changes")]
      : []),
    ...(takes?.sessions.length
      ? [
          t("Finished side sessions are archived too: {{names}}", {
            names: named(takes.sessions),
          }),
        ]
      : []),
  ];
  return (
    look: SessionStanding | null | undefined,
    client: string,
  ): { there: ArchiveWay; here: ArchiveWay } => {
    const here = {
      label: t("Agent HUD only"),
      lines: [ways.stays(look ?? { clientName: client })],
      state: "now" as const,
    };
    if (!look)
      return {
        there: {
          label: t("Archive in its client too"),
          lines: [
            look === null ? t("Couldn't check right now") : t("Checking…"),
          ],
          state: look === null ? "cannot" : "asking",
        },
        here,
      };
    const offered = goesAlong(look.along);
    return {
      there: {
        label: offered
          ? t("Archive in {{client}} too", { client: look.archiver })
          : t("Can't be archived in {{client}}", {
              client: look.clientName ?? look.archiver,
            }),
        lines: offered
          ? [...ways.lines(look), ...besides(look)]
          : ways.lines(look),
        state: !offered ? "cannot" : waits(look.along) ? "waits" : "now",
      },
      here,
    };
  };
}

/** Where a session is archived: in its own client, or why in Agent HUD alone. */
export function useInClient() {
  const t = useT();
  const { cannot } = archiveWays(t);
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
              // Its driver's code for it, or its own words.
              { client, reason: cannot(said, client) ?? said },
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
