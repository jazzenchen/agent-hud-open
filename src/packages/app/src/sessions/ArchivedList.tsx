import { Button } from "@agent-hud/ui/components/button";
import { Card } from "@agent-hud/ui/components/card";
import {
  HUDArtwork as HUDLogo,
  sessionArtworkSource,
} from "@agent-hud/hud/HUDArtwork";
import type { Snapshot } from "@agent-hud/protocol";
import { MovingRow } from "@agent-hud/ui/components/moving-row";
import { dateFormat, type Language } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { sessionClient } from "../lib/sessions";
import { rowKey } from "../lib/listed-rows";
import type { SessionArchive } from "../lib/use-archive";
import { useInClient } from "./archive-words";
import { ArchivingAgents } from "./ArchivingAgents";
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

/** The archived sessions a search finds, the latest first, each to restore
 * where its own client lets Agent HUD. */
export function ArchivedList({
  archive,
  searching,
  providers,
  theme,
  selectedId,
  onSelect,
}: {
  archive: SessionArchive;
  searching: boolean;
  providers: Snapshot["providers"];
  theme: Theme;
  selectedId: string | null;
  onSelect: (id: string) => void;
}) {
  const t = useT();
  const { language } = useFormat();
  const inClient = useInClient();
  if (!archive.list)
    return archive.error ? (
      <div role="alert" style={{ color: theme.secondary, fontSize: 12 }}>
        {archive.error}
      </div>
    ) : (
      <RowsPlaceholder count={3} theme={theme} />
    );
  const { total } = archive.list;
  const sessions = archive.archivedRows ?? archive.list.sessions;
  const agents = <ArchivingAgents agents={archive.list.agents} theme={theme} />;
  if (sessions.length === 0)
    return (
      <>
        <Card style={card(theme)} className={reveal}>
          <span style={{ color: theme.secondary, fontSize: 12 }}>
            {searching ? t("No matching sessions") : t("No archived sessions")}
          </span>
        </Card>
        {agents}
      </>
    );
  return (
    <>
      <Card
        className={reveal}
        style={{ ...card(theme, "0"), overflow: "hidden", gap: 0 }}
      >
        {sessions.map((session, index) => {
          const restoring = archive.isRestoring(session);
          const selected = session.id === selectedId;
          const key = rowKey(session);
          return (
            <MovingRow key={key} motion={archive.restoring.of(key)}>
              <div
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
                      source={sessionArtworkSource(session)}
                      size={13}
                      light={theme.light}
                    />
                    <strong
                      style={{ ...clipped, fontSize: 13, fontWeight: 600 }}
                    >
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
                      session.archivedAt &&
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
                {session.restores && (
                  <button
                    type="button"
                    disabled={restoring}
                    className={restoring ? "breathes" : undefined}
                    onClick={() => void archive.restore(session)}
                    style={{
                      ...plain,
                      color: theme.action,
                      fontSize: 12,
                      flexShrink: 0,
                      cursor: restoring ? "default" : "pointer",
                    }}
                  >
                    {t("Restore [session]")}
                  </button>
                )}
              </div>
            </MovingRow>
          );
        })}
      </Card>
      {sessions.length < total && (
        <div style={{ ...row, justifyContent: "center", paddingTop: 12 }}>
          <Button variant="outline" size="sm" onClick={archive.more}>
            {t("Load more ({{remaining}} remaining)", {
              remaining: total - sessions.length,
            })}
          </Button>
        </div>
      )}
      {agents}
    </>
  );
}
