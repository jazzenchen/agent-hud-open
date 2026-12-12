import { useState } from "react";
import { Archive, Check, LoaderCircle } from "lucide-react";
import type { ArchiveProposal, RequestDecision } from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { listSeparator } from "@agent-hud/ui/format";
import { HUDArtwork } from "../HUDArtwork";
import { clientDisplayName } from "../IslandNews";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertFill, onAlertFill, permissionColors } from "../tokens";
import { CardButton } from "./CardButton";

/** Most the list grows to before it scrolls, in pixels. */
const LIST_MAX_HEIGHT = 216;

const keyOf = (session: { source: string; id: string }) =>
  `${session.source}/${session.id}`;

/** A session's folder: the last part of its path. */
const folderOf = (cwd: string | null) =>
  cwd?.split(/[\\/]/).filter(Boolean).pop() ?? null;

/** Sessions an agent proposes to archive: its reason, the whole list with
 * every one picked, and one confirmation for those still picked. */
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
  const { reason, sessions } = proposal;
  const picked = sessions.filter((session) => !leftOut.has(keyOf(session)));

  const ink = (alpha: number) =>
    light ? `rgba(0,0,0,${alpha})` : `rgba(255,255,255,${alpha})`;
  const ground = useGround(light);
  const controls = permissionColors(ground);
  const signal = alertFill("warning", ground);
  const hereOnly = [
    ...new Set(
      picked
        .filter((session) => !session.passes)
        .map((session) => clientDisplayName(session.source)),
    ),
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
          ...cardColumn(0),
          maxHeight: LIST_MAX_HEIGHT,
          overflowY: "auto",
          borderRadius: 6,
          background: light ? "rgba(0,0,0,0.045)" : "rgba(255,255,255,0.055)",
        }}
      >
        {sessions.map((session) => {
          const key = keyOf(session);
          const chosen = !leftOut.has(key);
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
                  <Check size={7} strokeWidth={3} color={onAlertFill(ground)} />
                )}
              </span>
              <HUDArtwork source={session.source} size={12} light={light} />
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
                {session.title || t("Untitled session")}
              </span>
              {folder && (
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
                  {folder}
                </span>
              )}
            </button>
          );
        })}
      </div>
      {hereOnly.length > 0 && (
        <div style={{ fontSize: 10, lineHeight: 1.4, color: ink(0.5) }}>
          {t("In Agent HUD only: {{clients}}", {
            clients: hereOnly.join(listSeparator(language)),
          })}
        </div>
      )}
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
            })
          }
          fill={controls.allowFill}
          color={controls.onAllow}
          style={{
            opacity: picked.length === 0 ? 0.45 : 1,
            fontVariantNumeric: "tabular-nums",
          }}
        >
          {pending ? (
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
