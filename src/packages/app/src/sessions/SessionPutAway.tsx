import { useEffect, type CSSProperties } from "react";
import type { Session } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import type { SessionArchive } from "../lib/use-archive";
import { ArchiveMenu, useArchiveMenu } from "./ArchiveMenu";
import { useInClient } from "./archive-words";
import { plain, type Theme } from "./SessionTheme";

/** Archives the open session, or restores one that is `archived`: beside its
 * title, with where it is done where that is not from here. */
export function SessionPutAway({
  session,
  client,
  archived,
  archive,
  theme,
}: {
  session: Session;
  client: string;
  archived: Pick<Session, "inClient" | "restores"> | undefined;
  archive: SessionArchive;
  theme: Theme;
}) {
  const t = useT();
  const inClient = useInClient();
  const menu = useArchiveMenu(archive, session);
  const listed = !archived;
  const look = archive.look;
  useEffect(() => {
    if (listed) void look({ source: session.source, id: session.id });
  }, [look, listed, session.source, session.id]);
  const busy = archive.isRestoring(session);
  const button: CSSProperties = {
    ...plain,
    color: theme.action,
    fontSize: 11,
    flexShrink: 0,
    paddingTop: 4,
    opacity: busy ? 0.5 : 1,
  };
  if (!archived)
    return (
      <ArchiveMenu
        session={session}
        archive={archive}
        menu={menu}
        light={theme.light}
      >
        <button type="button" style={button}>
          {menu.label}
        </button>
      </ArchiveMenu>
    );
  if (archived.restores === false)
    return (
      <span style={{ ...button, color: theme.secondary }}>
        {inClient({
          archiver: client,
          inClient: archived.inClient ?? "archived",
          restores: false,
        })}
      </span>
    );
  return (
    <button
      type="button"
      disabled={busy}
      onClick={() => void archive.restore(session)}
      style={button}
    >
      {t("Restore [session]")}
    </button>
  );
}
