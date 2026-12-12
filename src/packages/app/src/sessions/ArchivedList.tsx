import { Card } from "@agent-hud/ui/components/card";
import { HUDArtwork as HUDLogo } from "@agent-hud/hud/HUDArtwork";
import type { ArchivedSession, Snapshot } from "@agent-hud/protocol";
import { dateFormat, type Language } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { sessionClient } from "../lib/sessions";
import type { SessionArchive } from "../lib/use-archive";
import { reveal } from "./SessionMotion";
import { RowsPlaceholder } from "./SessionPlaceholders";
import {
  card,
  clipped,
  dateLocale,
  plain,
  projectName,
  row,
  type Theme,
} from "./SessionTheme";

/** How an archived session stands in its own client, in a few words. */
export function useInClient(providers: Snapshot["providers"]) {
  const t = useT();
  return (session: Pick<ArchivedSession, "source" | "inClient">) => {
    const client = sessionClient({ source: session.source }, providers);
    switch (session.inClient) {
      case "archived":
        return t("Also archived in {{client}}", { client });
      case "waiting":
        return t("Waiting for {{client}}", { client });
      case "no":
        return t("Archived in Agent HUD only");
    }
  };
}

/** When a session was archived: the time today, the day before that. */
function archivedTime(at: string, language: Language): string {
  const time = new Date(at);
  const today = time.toDateString() === new Date().toDateString();
  return dateFormat(
    dateLocale(language),
    today
      ? { hour: "2-digit", minute: "2-digit", hour12: false }
      : { month: "short", day: "numeric" },
  ).format(time);
}

/** The sessions archived in Agent HUD, the latest first, each to restore. */
export function ArchivedList({
  archive,
  search,
  providers,
  theme,
  selectedId,
  onSelect,
}: {
  archive: SessionArchive;
  search: string;
  providers: Snapshot["providers"];
  theme: Theme;
  selectedId: string | null;
  onSelect: (id: string) => void;
}) {
  const t = useT();
  const { language } = useFormat();
  const inClient = useInClient(providers);
  const wanted = search.trim().toLocaleLowerCase();
  const sessions = archive.sessions?.filter((session) =>
    [session.title, session.cwd, sessionClient(session, providers)].some(
      (text) => text?.toLocaleLowerCase().includes(wanted),
    ),
  );
  if (!sessions)
    return archive.error ? (
      <div role="alert" style={{ color: theme.secondary, fontSize: 12 }}>
        {archive.error}
      </div>
    ) : (
      <RowsPlaceholder count={3} theme={theme} />
    );
  if (sessions.length === 0)
    return (
      <Card style={card(theme)} className={reveal}>
        <span style={{ color: theme.secondary, fontSize: 12 }}>
          {wanted ? t("No matching sessions") : t("No archived sessions")}
        </span>
      </Card>
    );
  return (
    <Card
      className={reveal}
      style={{ ...card(theme, "0"), overflow: "hidden", gap: 0 }}
    >
      {sessions.map((session, index) => {
        const restoring = archive.isRestoring(session);
        const selected = session.id === selectedId;
        return (
          <div
            key={`${session.source}/${session.id}`}
            style={{
              ...row,
              gap: 12,
              padding: "10px 14px 9px",
              borderTop: index === 0 ? 0 : `1px solid ${theme.divider}`,
              background: selected ? theme.pick : "transparent",
              transition: "background-color 140ms ease",
            }}
          >
            <button
              type="button"
              aria-current={selected || undefined}
              onClick={() => onSelect(session.id)}
              style={{
                ...plain,
                flex: 1,
                minWidth: 0,
                display: "grid",
                gap: 4,
              }}
            >
              <span style={{ ...row, gap: 6, minWidth: 0 }}>
                <HUDLogo
                  source={session.source}
                  size={13}
                  light={theme.light}
                />
                <strong style={{ ...clipped, fontSize: 13, fontWeight: 600 }}>
                  {session.title || t("Untitled session")}
                </strong>
              </span>
              <span
                style={{ ...clipped, color: theme.secondary, fontSize: 11 }}
                title={session.cwd ?? undefined}
              >
                {[
                  session.project && projectName(session.project, language),
                  sessionClient(session, providers),
                  t("Archived {{time}}", {
                    time: archivedTime(session.archivedAt, language),
                  }),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
              <span
                style={{ ...clipped, color: theme.secondary, fontSize: 11 }}
              >
                {inClient(session)}
              </span>
            </button>
            <button
              type="button"
              disabled={restoring}
              onClick={() => void archive.restore(session)}
              style={{
                ...plain,
                color: theme.action,
                fontSize: 12,
                flexShrink: 0,
                opacity: restoring ? 0.5 : 1,
                cursor: restoring ? "default" : "pointer",
              }}
            >
              {t("Restore [session]")}
            </button>
          </div>
        );
      })}
    </Card>
  );
}
