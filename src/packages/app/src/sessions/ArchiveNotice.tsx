import { Archive, X } from "lucide-react";
import { useT } from "@agent-hud/ui/format-context";
import type { ArchiveNote, SessionArchive } from "../lib/use-archive";
import { useInClient, useNotRestored } from "./archive-words";
import { reveal } from "./SessionMotion";
import { clipped, plain, row, type Theme } from "./SessionTheme";

/** What was just archived, over the list's foot, where it moves no row: the
 * session, whether its own client archived it too, and the way to take it
 * back. What is said of it is said once more to someone who hears the page. */
export function ArchiveNotice({
  archive,
  theme,
}: {
  archive: SessionArchive;
  theme: Theme;
}) {
  const t = useT();
  const inClient = useInClient();
  const notRestored = useNotRestored();
  const { note } = archive;
  const words = (note: ArchiveNote) => {
    switch (note.kind) {
      case "archived":
        return inClient(note.session);
      case "notRestored":
        return notRestored(note.session);
    }
  };
  // It stays where it is whatever is shown, so that every change of it is
  // read; in a box of its own, as it would otherwise make the window longer.
  const spoken = (
    <div style={{ position: "relative" }}>
      <p role="status" className="sr-only">
        {archive.spoken}
      </p>
    </div>
  );
  if (!note) return spoken;
  return (
    <>
      {spoken}
      <div
        className={reveal}
        style={{
          ...row,
          position: "sticky",
          bottom: 12,
          zIndex: 2,
          boxShadow: "0 4px 16px rgb(0 0 0 / 0.14)",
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
              {note.session.title || t("Untitled session")}
            </span>
            <span
              style={{ ...clipped, flex: "1 0 0", color: theme.secondary }}
              title={words(note)}
            >
              {words(note)}
            </span>
          </>
        )}
        {note.kind === "archived" && note.session.restores && (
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
          style={{
            ...plain,
            color: theme.secondary,
            flexShrink: 0,
            height: 13,
          }}
        >
          <X size={13} />
        </button>
      </div>
    </>
  );
}
