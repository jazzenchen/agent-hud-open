import type {
  ArchivedSession,
  SessionCame,
  SessionStanding,
} from "@agent-hud/protocol";
import { listSeparator } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";

/** How many of the sessions archived along a button names. */
const NAMED = 3;

/** What archiving a session does, as its button says before the click:
 * whether the session's own client archives it too, and what that client does
 * besides. `look` is the computer's word on it; none yet, only the act. */
export function useArchiveLabel() {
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
  return (
    look: SessionStanding | undefined,
  ): { label: string; besides: string[] } => {
    if (!look) return { label: t("Archive"), besides: [] };
    const client = look.archiver;
    const besides = [];
    if (look.takes?.worktree)
      besides.push(
        t("Its worktree is deleted, unless it has uncommitted changes"),
      );
    if (look.takes?.sessions.length)
      besides.push(
        t("Finished side sessions are archived too: {{names}}", {
          names: named(look.takes.sessions),
        }),
      );
    switch (look.along) {
      case "yes":
      case "whenFree":
        return { label: t("Archive · {{client}} too", { client }), besides };
      case "whenRunning":
        return {
          label: t("Archive · {{client}} once open", { client }),
          besides,
        };
      case "needsPlugin":
      case "no":
        return { label: t("Archive · Agent HUD only"), besides: [] };
    }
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
        return t("{{client}} isn't running, archived there later", { client });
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

/** Why a session stayed archived in its own client. */
export function useNotRestored() {
  const t = useT();
  return ({ archiver: client, why }: SessionCame & { archiver: string }) =>
    why === "notRunning"
      ? t("Open {{client}} to restore it", { client })
      : t("{{client}} didn't restore it", { client });
}
