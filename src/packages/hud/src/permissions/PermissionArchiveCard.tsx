import { sessionArtworkSource } from "../agent-artwork";
import { useState } from "react";
import { Archive, Ban, Check, Clock, LoaderCircle } from "lucide-react";
import type { ArchiveProposal, RequestDecision } from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { listSeparator } from "@agent-hud/ui/format";
import { Struck } from "@agent-hud/ui/components/moving-row";
import type { Motion } from "@agent-hud/ui/lib/leaving";
import { HUDArtwork } from "../HUDArtwork";
import { besidesArchiving, goesAlong, waits } from "../archive-along";
import { archiveWays } from "../archive-ways";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertFill, onAlertFill, permissionColors } from "../tokens";
import { CardButton } from "./CardButton";

/** A session that is archived: its line is drawn, and stands. */
const STRUCK: Motion = { phase: "drawing", struck: true, late: 0 };

/** Most the list grows to before it scrolls, in pixels. */
const LIST_MAX_HEIGHT = 264;

const keyOf = (session: { source: string; id: string }) =>
  `${session.source}/${session.id}`;

/** A session's folder: the last part of its path. */
const folderOf = (cwd: string | null) =>
  cwd?.split(/[\\/]/).filter(Boolean).pop() ?? null;

type Proposed = ArchiveProposal["sessions"][number];

/** Sessions an agent proposes to archive: its reason, the whole list with
 * every one picked, and one confirmation for those still picked. Those whose
 * own client archives them too stand apart from those archived in Agent HUD
 * alone, each kind under the names of its agents, and the person chooses once
 * for all of them whether those clients do. Each of the two ways says what it
 * does; where no client can, the first stays in sight and says why. */
export function PermissionArchiveCard({
  title,
  proposal,
  disabled,
  pending,
  light = false,
  answer,
}: {
  /** What is proposed, in Core's words: "Archive 7 sessions". */
  title: string;
  proposal: ArchiveProposal;
  disabled: boolean;
  pending: boolean;
  light?: boolean;
  answer: (decision: RequestDecision) => void | Promise<void>;
}) {
  const t = useT();
  const { language } = useFormat();
  const [leftOut, setLeftOut] = useState<ReadonlySet<string>>(new Set());
  const [alone, setAlone] = useState(false);
  const { reason, progress } = proposal;
  // Once confirmed, here or on a phone, it shows what was chosen there.
  const some = proposal.sessions.some(({ along }) => goesAlong(along));
  const hereOnly = progress?.hereOnly ?? (alone || !some);
  const has = (keys: { source: string; id: string }[], key: string) =>
    keys.some((each) => keyOf(each) === key);
  const keeps = (key: string) =>
    progress ? has(progress.chosen, key) : !leftOut.has(key);
  // Chosen for Agent HUD alone, all of them stand there.
  const sessions =
    hereOnly && some
      ? proposal.sessions.map((session) => ({
          ...session,
          along: "no" as const,
        }))
      : proposal.sessions;
  const { lines, stayEach, ofEach } = archiveWays(t);
  const going = proposal.sessions.filter(({ along }) => goesAlong(along));
  const staying = proposal.sessions.filter(({ along }) => !goesAlong(along));
  const picked = sessions.filter((session) => keeps(keyOf(session)));

  const ink = (alpha: number) =>
    light ? `rgba(0,0,0,${alpha})` : `rgba(255,255,255,${alpha})`;
  const ground = useGround(light);
  const controls = permissionColors(ground);
  const signal = alertFill("warning", ground);
  const groups = [
    {
      heading: (clients: string) =>
        t("Archived there too: {{clients}}", { clients }),
      why: [],
      sessions: sessions.filter((session) => goesAlong(session.along)),
    },
    {
      heading: (clients: string) =>
        t("In Agent HUD only: {{clients}}", { clients }),
      // Why those clients do not; where none does, the first way says it.
      why: some ? ofEach(staying, lines) : [],
      sessions: sessions.filter((session) => !goesAlong(session.along)),
    },
  ].filter((group) => group.sessions.length > 0);
  // What keeps a client that archives along from doing it at once.
  const later = ({ along, waitsFor }: Proposed) => {
    switch (along) {
      case "whenFree":
        return t("in use, archived later");
      case "whenRunning":
        return waitsFor === "session"
          ? t("no other session open, archived later")
          : t("not running, archived later");
      default:
        return null;
    }
  };
  const joined = (names: string[]) =>
    [...new Set(names)].join(listSeparator(language));
  // What the clients do besides, for those still picked.
  const besides = besidesArchiving(
    going.filter((session) => keeps(keyOf(session))),
  );
  const also = [
    besides.worktrees > 0 &&
      t("{{count}} worktrees without uncommitted changes are deleted", {
        count: besides.worktrees,
      }),
    besides.sessions.length > 0 &&
      t("Finished side sessions are archived too: {{names}}", {
        names: besides.sessions
          .map((session) => session.title || t("Untitled session"))
          .join(listSeparator(language)),
      }),
  ].filter((line) => line !== false);
  const ways = [
    {
      alone: false,
      offered: some,
      // Every client that does it does it later.
      later: some && going.every(({ along }) => waits(along)),
      label: some
        ? t("Archive in {{client}} too", {
            client: joined(going.map(({ archiver }) => archiver)),
          })
        : t("Can't be archived in {{client}}", {
            client: joined(
              staying.map((one) => one.clientName ?? one.archiver),
            ),
          }),
      lines: some ? [...ofEach(going, lines), ...also] : ofEach(staying, lines),
    },
    {
      alone: true,
      offered: true,
      later: false,
      label: t("Agent HUD only"),
      lines: stayEach(proposal.sessions),
    },
  ];
  const toggle = (key: string) =>
    setLeftOut((previous) => {
      const next = new Set(previous);
      if (!next.delete(key)) next.add(key);
      return next;
    });

  return (
    <div style={cardColumn(8)}>
      <div style={cardColumn(2)}>
        <div
          style={{
            fontSize: 12,
            fontWeight: 600,
            lineHeight: 1.4,
            color: ink(0.92),
          }}
        >
          {title}
        </div>
        {reason && (
          <div
            style={{
              fontSize: 11,
              lineHeight: 1.4,
              color: ink(0.55),
              overflowWrap: "anywhere",
            }}
          >
            {reason}
          </div>
        )}
      </div>
      <div
        role="group"
        aria-label={t("Sessions to archive")}
        style={{
          ...cardColumn(8),
          maxHeight: LIST_MAX_HEIGHT,
          overflowY: "auto",
        }}
      >
        {groups.map((group) => (
          <div
            key={group.heading("")}
            style={{ ...cardColumn(4), flexShrink: 0 }}
          >
            <div
              style={{
                padding: "0 2px",
                fontSize: 11,
                fontWeight: 500,
                lineHeight: 1.4,
                color: ink(0.72),
              }}
            >
              {group.heading(
                [...new Set(group.sessions.map(({ agent }) => agent))].join(
                  listSeparator(language),
                ),
              )}
              {group.why.map((line) => (
                <span
                  key={line}
                  style={{
                    display: "block",
                    fontWeight: 400,
                    color: ink(0.55),
                    overflowWrap: "anywhere",
                  }}
                >
                  {line}
                </span>
              ))}
            </div>
            <div
              style={{
                ...cardColumn(0),
                borderRadius: 6,
                background: light
                  ? "rgba(0,0,0,0.045)"
                  : "rgba(255,255,255,0.055)",
              }}
            >
              {group.sessions.map((session) => {
                const key = keyOf(session);
                const chosen = keeps(key);
                const archived = progress && has(progress.archived, key);
                const folder = folderOf(session.cwd);
                return (
                  <button
                    key={key}
                    type="button"
                    role="checkbox"
                    aria-checked={chosen}
                    disabled={disabled}
                    onClick={() => toggle(key)}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 7,
                      width: "100%",
                      minHeight: 26,
                      flexShrink: 0,
                      padding: "4px 8px",
                      border: 0,
                      background: "transparent",
                      color: "inherit",
                      textAlign: "left",
                      fontFamily: "inherit",
                      fontSize: 11,
                      cursor: disabled ? "default" : "pointer",
                      opacity: chosen ? 1 : 0.5,
                      transition: "opacity 140ms ease",
                    }}
                  >
                    <span
                      aria-hidden="true"
                      style={{
                        width: 12,
                        height: 12,
                        borderRadius: 3,
                        border: `1.2px solid ${chosen ? signal : ink(0.28)}`,
                        background: chosen ? signal : "transparent",
                        display: "inline-grid",
                        placeItems: "center",
                        flexShrink: 0,
                      }}
                    >
                      {chosen && (
                        <Check
                          size={7}
                          strokeWidth={3}
                          color={onAlertFill(ground)}
                        />
                      )}
                    </span>
                    <HUDArtwork
                      source={sessionArtworkSource(session)}
                      size={12}
                      light={light}
                    />
                    <span
                      style={{
                        flex: "0 1 auto",
                        minWidth: 40,
                        color: ink(0.92),
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      <Struck
                        motion={archived ? STRUCK : undefined}
                        ink={ink(0.55)}
                      >
                        {session.title || t("Untitled session")}
                      </Struck>
                    </span>
                    {(later(session) ?? folder) && (
                      <span
                        style={{
                          flex: "1 100 0",
                          minWidth: 0,
                          color: ink(0.45),
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {waits(session.along) && (
                          <Clock
                            aria-hidden="true"
                            size={9}
                            style={{
                              display: "inline",
                              marginRight: 4,
                              verticalAlign: "-1px",
                            }}
                          />
                        )}
                        {later(session) ?? folder}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </div>
      <div
        role="radiogroup"
        aria-label={t("Where to archive them")}
        style={cardColumn(2)}
      >
        {ways.map(({ alone, offered, later, label, lines }) => (
          <button
            key={label}
            type="button"
            role="radio"
            aria-checked={hereOnly === alone}
            disabled={disabled || !offered}
            onClick={() => setAlone(alone)}
            style={{
              display: "flex",
              alignItems: "flex-start",
              gap: 7,
              padding: "3px 2px",
              border: 0,
              background: "transparent",
              color: ink(hereOnly === alone ? 0.92 : 0.55),
              textAlign: "left",
              fontFamily: "inherit",
              fontSize: 11,
              lineHeight: 1.4,
              cursor: !offered
                ? "not-allowed"
                : disabled
                  ? "default"
                  : "pointer",
              transition: "color 140ms ease",
            }}
          >
            <span
              aria-hidden="true"
              style={{
                width: 12,
                height: 12,
                marginTop: 2,
                boxSizing: "border-box",
                borderRadius: "50%",
                border:
                  hereOnly === alone
                    ? `4px solid ${signal}`
                    : `1.2px solid ${ink(offered ? 0.28 : 0.14)}`,
                flexShrink: 0,
              }}
            />
            <span style={{ flex: 1, minWidth: 0, overflowWrap: "anywhere" }}>
              <span style={offered ? undefined : { color: ink(0.32) }}>
                {label}
              </span>
              {later && (
                <>
                  {" "}
                  <Clock
                    role="img"
                    aria-label={t("Later")}
                    size={10}
                    color={ink(0.55)}
                    style={{
                      display: "inline",
                      marginLeft: 2,
                      verticalAlign: "-1px",
                    }}
                  />
                </>
              )}
              {lines.map((line) => (
                <span key={line} style={{ display: "block", color: ink(0.55) }}>
                  {line}
                </span>
              ))}
            </span>
            {!offered && (
              <Ban
                role="img"
                aria-label={t("Unavailable")}
                size={12}
                color={ink(0.45)}
                style={{ flexShrink: 0, marginTop: 2 }}
              />
            )}
          </button>
        ))}
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span style={{ flex: 1 }} />
        <CardButton
          disabled={disabled}
          onClick={() => void answer({ kind: "leave" })}
          edge={ink(0.18)}
          color={ink(0.55)}
        >
          {t("Don't archive")}
        </CardButton>
        <CardButton
          disabled={disabled || picked.length === 0}
          onClick={() =>
            void answer({
              kind: "archive",
              sessions: picked.map(({ source, id }) => ({ source, id })),
              hereOnly,
            })
          }
          fill={controls.allowFill}
          color={controls.onAllow}
          style={{
            opacity: picked.length === 0 ? 0.45 : 1,
            fontVariantNumeric: "tabular-nums",
          }}
        >
          {pending || progress ? (
            <LoaderCircle size={9} className="animate-spin" />
          ) : (
            <Archive size={9} strokeWidth={2.4} />
          )}
          {t("Archive {{count}}", { count: picked.length })}
        </CardButton>
      </div>
    </div>
  );
}
