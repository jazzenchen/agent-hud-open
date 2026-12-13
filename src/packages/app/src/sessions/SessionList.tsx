import type { CSSProperties, ReactNode } from "react";
import { ChevronRight } from "lucide-react";
import { Card } from "@agent-hud/ui/components/card";
import { Button } from "@agent-hud/ui/components/button";
import type { Session, Snapshot } from "@agent-hud/protocol";
import { MovingRow } from "@agent-hud/ui/components/moving-row";
import type { Motion } from "@agent-hud/ui/lib/leaving";
import { byDay, rowKey } from "../lib/listed-rows";
import { sessionClient } from "../lib/sessions";
import type { SessionArchive } from "../lib/use-archive";
import type { useSessions } from "../lib/use-sessions";
import { DayHeader, RowGrid, rowGridFor } from "./SessionListSection";
import { reveal, useSettled } from "./SessionMotion";
import { ListPlaceholder, RowsPlaceholder } from "./SessionPlaceholders";
import { SessionRow } from "./SessionRow";
import { TodayCard } from "./TodayCard";
import {
  card,
  compact,
  dayStart,
  earlier,
  moneyText,
  row,
  sessionMoney,
  titleForDay,
  type Arrangement,
  type Theme,
} from "./SessionTheme";
import { useFormat, useT } from "@agent-hud/ui/format-context";

/** A card of rows: those that come after it was drawn fade in on their own. */
function RowsCard({
  style,
  rows,
}: {
  style: CSSProperties;
  rows: (arrived: boolean) => ReactNode;
}) {
  const settled = useSettled();
  return <Card style={style}>{rows(settled)}</Card>;
}

/**
 * The Sessions list under its controls: what is loading or failed, today's
 * card, the rows under their days (or the last 24 hours), and more to load.
 * What replaces the grey shapes, and each day or row that comes later,
 * fades in.
 */
export function SessionList({
  list,
  arrangement,
  filtering,
  now,
  providers,
  active,
  flipped,
  onFlip,
  onSelect,
  archive,
  theme,
  selectedId = null,
  narrow = false,
}: {
  list: ReturnType<typeof useSessions>;
  arrangement: Arrangement;
  /** A search, a project or a source narrows the list. */
  filtering: boolean;
  now: number;
  providers: Snapshot["providers"];
  active: boolean;
  /** The days folded or opened against their default (only today starts open). */
  flipped: Set<number>;
  onFlip: (day: number) => void;
  onSelect: (id: string) => void;
  /** Archives a session from its row. */
  archive: SessionArchive;
  theme: Theme;
  /** The session shown beside the list, marked in it. */
  selectedId?: string | null;
  /** The list's column is narrow: its rows give the title more room. */
  narrow?: boolean;
}) {
  const t = useT();
  const { language } = useFormat();
  const today = dayStart(now);
  const filtered = list.page?.items ?? [];
  const partial = Boolean(list.page && filtered.length < list.page.total);
  const days = list.page?.days ?? [];
  // A row that is leaving is drawn only in the list it was archived from.
  const rows = archive.rows.filter((each) => each.list === list.page?.key);
  const shown = rows.map(({ session }) => session);
  const grouped = byDay(rows, days).map((group) => ({
    ...group,
    key: group.day.start === null ? earlier : Date.parse(group.day.start),
  }));
  const { leaving } = archive;
  // A day whose last sessions are leaving goes with them.
  const ends = (sessions: Session[]): Motion | undefined => {
    const phases = sessions.map((each) => leaving.of(rowKey(each))?.phase);
    const all = (...these: string[]) =>
      phases.every((phase) => phase && these.includes(phase));
    const phase = all("closing")
      ? "closing"
      : all("wiping", "closing")
        ? "wiping"
        : null;
    return phase ? { phase, struck: false, late: 0 } : undefined;
  };
  const todayFigures = days.find(
    (day) => day.start !== null && Date.parse(day.start) === today,
  );
  const cards = (sessions: Session[], noMargin = false) => (
    <RowsCard
      style={{
        ...card(theme, "0"),
        overflow: "hidden",
        gap: 0,
        marginBottom: noMargin ? 0 : 18,
      }}
      rows={(arrived) =>
        sessions.map((session, index) => {
          const key = rowKey(session);
          const comes = leaving.comes(key);
          return (
            <MovingRow
              key={session.id}
              motion={ends(sessions) ? undefined : leaving.of(key)}
              comes={comes}
              onCame={() => leaving.came(key)}
            >
              <SessionRow
                session={session}
                client={sessionClient(session, providers)}
                first={index === 0}
                selected={session.id === selectedId}
                now={now}
                theme={theme}
                onSelect={() => onSelect(session.id)}
                archive={archive}
                arrived={arrived && !comes}
              />
            </MovingRow>
          );
        })
      }
    />
  );

  return (
    <RowGrid.Provider value={rowGridFor(narrow)}>
      {/* Until the first page is read, its shape in grey, never "no sessions". */}
      {!list.page && !list.error && (
        <ListPlaceholder today={arrangement === "day"} theme={theme} />
      )}
      {list.error && (
        <div
          role="alert"
          style={{
            ...row,
            color: theme.secondary,
            fontSize: 12,
            marginBottom: 12,
          }}
        >
          <span>{list.error}</span>
          <Button variant="ghost" size="sm" onClick={list.retry}>
            {t("Retry")}
          </Button>
        </div>
      )}
      {partial && (
        <div
          style={{
            color: theme.secondary,
            fontSize: 11,
            marginBottom: 12,
            padding: "0 2px",
          }}
        >
          {t("Showing {{shown}} of {{total}} sessions.", {
            shown: filtered.length,
            total: list.page!.total,
          })}
        </div>
      )}
      {todayFigures && (
        <TodayCard day={todayFigures} theme={theme} onSelect={onSelect} />
      )}
      {arrangement === "active"
        ? shown.length > 0 && (
            <div className={reveal}>
              <DayHeader
                title={t("Last 24 hours")}
                count={list.page!.total}
                open
                folded=""
                theme={theme}
                chevron={null}
              />
              {cards(shown)}
            </div>
          )
        : grouped.map((group) => {
            const open = (group.key === today) !== flipped.has(group.key);
            const money = sessionMoney(group.day);
            return (
              <MovingRow key={group.key} motion={ends(group.sessions)}>
                <div className={reveal}>
                  <DayHeader
                    title={titleForDay(group.key, today, language)}
                    count={group.day.sessions}
                    open={open}
                    folded={[
                      money.value !== null ? moneyText(money, language) : null,
                      group.day.tokens > 0 ? compact(group.day.tokens) : "—",
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                    theme={theme}
                    onToggle={() => onFlip(group.key)}
                    chevron={
                      <ChevronRight
                        size={10}
                        style={{
                          transform: open ? "rotate(90deg)" : "rotate(0deg)",
                          alignSelf: "center",
                          flexShrink: 0,
                          transition:
                            "transform 180ms cubic-bezier(0.22, 1, 0.36, 1)",
                        }}
                      />
                    }
                  />
                  <div
                    style={{
                      display: "grid",
                      gridTemplateRows: open ? "1fr" : "0fr",
                      opacity: open ? 1 : 0,
                      marginBottom: open ? 18 : 0,
                      transition:
                        "grid-template-rows 220ms cubic-bezier(0.22, 1, 0.36, 1), opacity 180ms ease, margin-bottom 220ms ease",
                    }}
                  >
                    <div style={{ overflow: "hidden", minHeight: 0 }}>
                      {cards(group.sessions, true)}
                    </div>
                  </div>
                </div>
              </MovingRow>
            );
          })}
      {list.page && shown.length === 0 && !list.error && (
        <Card style={card(theme)} className={reveal}>
          <span style={{ color: theme.secondary, fontSize: 12 }}>
            {filtering
              ? t("No matching sessions")
              : arrangement === "active"
                ? t("No sessions active in the last 24 hours")
                : t("No sessions in the last 7 days")}
          </span>
        </Card>
      )}
      {list.loadingMore && (
        <div role="status" style={{ marginBottom: 18 }}>
          <RowsPlaceholder count={3} theme={theme} />
        </div>
      )}
      {list.page?.nextOffset !== null && list.page && !list.loadingMore && (
        <div
          style={{
            ...row,
            justifyContent: "center",
            padding: "8px 0 20px",
          }}
        >
          <Button
            variant="outline"
            size="sm"
            disabled={!active || list.loading}
            onClick={() => {
              void list.loadMore();
            }}
          >
            {t("Load more ({{remaining}} remaining)", {
              remaining: Math.max(0, list.page.total - filtered.length),
            })}
          </Button>
        </div>
      )}
    </RowGrid.Provider>
  );
}
