import { Archive, X } from "lucide-react";
import type { Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import type { SessionArchive } from "../lib/use-archive";
import { useInClient } from "./archive-words";
import { reveal } from "./SessionMotion";
import { clipped, plain, row, type Theme } from "./SessionTheme";

/** What was just archived, under the list's controls: the session, whether its own
 * client archived it too, and the way to take it back. */
export function ArchiveNotice({
  archive,
  providers,
  theme,
}: {
  archive: SessionArchive;
  providers: Snapshot["providers"];
  theme: Theme;
}) {
  const t = useT();
  const inClient = useInClient(providers);
  const { note } = archive;
  if (!note) return null;
  const title =
    note.kind === "archived"
      ? note.session.title
      : note.kind === "archiving"
        ? note.title
        : null;
  return (
    <div
      role={note.kind === "failed" ? "alert" : "status"}
      className={reveal}
      style={{
        ...row,
        gap: 8,
        minHeight: 32,
        padding: "6px 10px 6px 12px",
        borderRadius: 8,
        border: `1px solid ${theme.border}`,
        background: theme.card,
        fontSize: 12,
      }}
    >
      <Archive size={13} color={theme.secondary} style={{ flexShrink: 0 }} />
      {note.kind === "failed" ? (
        <span style={{ flex: 1, minWidth: 0 }}>{note.reason}</span>
      ) : (
        <>
          <span style={{ ...clipped, flex: "0 1 auto", fontWeight: 500 }}>
            {title || t("Untitled session")}
          </span>
          <span style={{ ...clipped, flex: "1 0 0", color: theme.secondary }}>
            {note.kind === "archived"
              ? inClient(note.session)
              : t("Archiving…")}
          </span>
        </>
      )}
      {note.kind === "archived" && (
        <button
          type="button"
          disabled={archive.isRestoring(note.session)}
          onClick={() => void archive.restore(note.session)}
          style={{ ...plain, color: theme.action, flexShrink: 0 }}
        >
          {t("Restore [session]")}
        </button>
      )}
      <button
        type="button"
        aria-label={t("Close")}
        onClick={archive.dismiss}
        style={{ ...plain, color: theme.secondary, flexShrink: 0, height: 13 }}
      >
        <X size={13} />
      </button>
    </div>
  );
}
