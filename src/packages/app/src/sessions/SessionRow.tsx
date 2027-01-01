import { useMemo, useState, type CSSProperties } from "react";
import { Archive } from "lucide-react";
import type { Session } from "@agent-hud/protocol";
import { Struck } from "@agent-hud/ui/components/moving-row";
import { stackTurnBars } from "../lib/session-charts";
import { sessionHelp, sessionWhere } from "../lib/sessions";
import { rowKey } from "../lib/listed-rows";
import type { SessionArchive } from "../lib/use-archive";
import { Tween, useTween } from "../statistics/motion";
import { FIGURES_WIDTH, useRowGrid } from "./SessionListSection";
import { accountAt, moneyAt, reveal, tokensAt } from "./SessionMotion";
import { ArchiveMenu } from "./ArchiveMenu";
import { TurnSparkline } from "./TurnSparkline";
import {
  clipped,
  moneyText,
  numeric,
  plain,
  row,
  sessionMoney,
  statusLine,
  type Theme,
  moneyHelp,
} from "./SessionTheme";
import { useFormat, useT } from "@agent-hud/ui/format-context";

/** A row's context: how full, with its bar (amber from 80%), else its tokens. */
function ContextFigure({ session, theme }: { session: Session; theme: Theme }) {
  const t = useT();
  const fill =
    session.contextFill != null
      ? session.contextFill * 100
      : session.contextPercent != null
        ? session.contextPercent
        : null;
  // The bar and its figure move together, from empty when first drawn.
  const shown = useTween(fill ?? 0);
  // Per-turn billing totals give no measurement for the latest context.
  if (session.source === "trae-cn") {
    return (
      <span
        title={t(
          "TRAE CN reports turn totals. Current context usage is unknown.",
        )}
      >
        {t("Context")} {t("Unknown")}
      </span>
    );
  }
  if (fill === null) {
    return session.contextTokens != null ? (
      <span style={{ ...row, gap: 6, justifyContent: "flex-end" }}>
        <span>{t("Context")}</span>
        <span style={{ color: theme.text, ...numeric }}>
          <Tween value={session.contextTokens} format={tokensAt} />
        </span>
      </span>
    ) : null;
  }
  return (
    <span
      style={{ ...row, gap: 6, justifyContent: "flex-end" }}
      title={t("The latest call's context as a share of the model's window")}
    >
      <span>{t("Context")}</span>
      <span
        aria-hidden="true"
        style={{
          display: "inline-block",
          width: 40,
          height: 4,
          background: theme.track,
          borderRadius: 4,
          overflow: "hidden",
          flexShrink: 0,
        }}
      >
        <span
          style={{
            display: "block",
            width: `${Math.min(100, Math.max(0, shown))}%`,
            height: "100%",
            background: fill >= 80 ? theme.warning : theme.secondary,
            transition: "background-color 200ms ease",
          }}
        />
      </span>
      <span
        style={{
          color: fill >= 80 ? theme.warning : theme.text,
          minWidth: 28,
          textAlign: "right",
          ...numeric,
        }}
      >
        {Math.round(shown)}%
      </span>
    </span>
  );
}

/**
 * One session as the phone lists it, in three columns: its title, model ·
 * project · client and its status line; its newest turns as a sparkline; its
 * tokens, cost and context. A click opens its page; the button at its turns'
 * end, there while the row is pointed at, archives it. Its figures move to new
 * values; a row that arrives after its card was drawn fades in.
 */
export function SessionRow({
  session,
  client,
  theme,
  now,
  onSelect,
  archive,
  first,
  selected = false,
  arrived = false,
}: {
  session: Session;
  /** The client that drives the session ("Codex Desktop"). */
  client: string;
  theme: Theme;
  now: number;
  onSelect: () => void;
  /** Archives it, by the button shown while the pointer or the keyboard is
   * on the row. */
  archive: SessionArchive;
  first: boolean;
  /** The session the detail beside the list shows. */
  selected?: boolean;
  /** The row came after its card was drawn (a new session, a page loaded). */
  arrived?: boolean;
}) {
  const t = useT();
  const { language } = useFormat();
  const [hovered, setHovered] = useState(false);
  const [fresh] = useState(arrived);
  const motion = archive.leaving.of(rowKey(session));
  const grid = useRowGrid();
  const money = sessionMoney(session);
  const bars = useMemo(
    () => (session.turnBars ? stackTurnBars(session.turnBars) : null),
    [session.turnBars],
  );
  const chip: CSSProperties = {
    height: 26,
    borderRadius: 7,
    display: "flex",
    alignItems: "center",
    color: theme.text,
    background: theme.surface,
    border: `1px solid ${theme.border}`,
  };
  const line: CSSProperties = {
    color: theme.secondary,
    fontSize: 11,
    minWidth: 0,
  };
  return (
    <div
      className={`group/row${fresh ? ` ${reveal}` : ""}`}
      style={{ position: "relative" }}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
    >
      <button
        type="button"
        className="session-statistics-row"
        onClick={onSelect}
        aria-current={selected || undefined}
        title={sessionHelp(session, client)}
        style={{
          ...plain,
          width: "100%",
          padding: "10px 14px 9px",
          display: "grid",
          gridTemplateColumns: grid.columns,
          columnGap: grid.gap,
          alignItems: "center",
          background: selected
            ? theme.light
              ? "rgba(0,0,0,.06)"
              : "rgba(255,255,255,.09)"
            : hovered
              ? theme.light
                ? "rgba(0,0,0,.03)"
                : "rgba(255,255,255,.04)"
              : "transparent",
          borderTop: first ? 0 : `1px solid ${theme.divider}`,
          transition: "background-color 140ms ease",
        }}
      >
        <span style={{ display: "grid", gap: 4, minWidth: 0 }}>
          <strong style={{ minWidth: 0, fontSize: 13, fontWeight: 600 }}>
            <Struck motion={motion} ink={theme.secondary}>
              {session.title || t("Untitled session")}
            </Struck>
          </strong>
          <span style={{ ...line, ...clipped }}>
            {sessionWhere(session, client).join(" · ")}
          </span>
          <span style={{ ...line, ...clipped }}>
            {statusLine(session, now, language)}
          </span>
        </span>
        <span style={{ minWidth: 0 }}>
          {bars && bars.length > 0 ? (
            <TurnSparkline
              bars={bars}
              theme={theme}
              label={
                session.turnBars?.by === "period"
                  ? t("New tokens of the last {{count}} periods", {
                      count: bars.length,
                    })
                  : t("New tokens of the last {{count}} turns", {
                      count: bars.length,
                    })
              }
            />
          ) : (
            <span
              style={{
                display: "block",
                height: 34,
                borderBottom: `1px solid ${theme.divider}`,
              }}
            />
          )}
        </span>
        <span
          style={{
            display: "grid",
            gap: 4,
            justifyItems: "end",
            minWidth: 0,
            ...line,
          }}
        >
          <strong
            style={{
              fontSize: 13,
              fontWeight: 600,
              color: theme.text,
              ...numeric,
            }}
          >
            {session.tokens > 0 ? (
              <Tween value={session.tokens} format={tokensAt} />
            ) : (
              "—"
            )}
          </strong>
          <span
            style={numeric}
            title={
              session.accountCost === undefined
                ? moneyHelp(money, language)
                : undefined
            }
          >
            {session.accountCost !== undefined ? (
              // A priced account's own estimate, in its currency (Open's SessionMoney).
              session.accountCost ? (
                <Tween
                  value={session.accountCost.amount}
                  format={accountAt(session.accountCost, language)}
                />
              ) : (
                "—"
              )
            ) : money.value !== null ? (
              <Tween value={money.value} format={moneyAt(money, language)} />
            ) : (
              moneyText(money, language)
            )}
          </span>
          <ContextFigure session={session} theme={theme} />
        </span>
      </button>
      {motion?.why && (
        // Why its client has not archived it yet, where its button was, for
        // a moment before the row goes.
        <span
          className={reveal}
          style={{
            ...chip,
            position: "absolute",
            right: 14 + FIGURES_WIDTH + grid.gap - 6,
            top: "50%",
            marginTop: -13,
            padding: "0 9px",
            fontSize: 11,
            whiteSpace: "nowrap",
          }}
        >
          {motion.why}
        </span>
      )}
      <ArchiveMenu
        session={session}
        client={client}
        archive={archive}
        light={theme.light}
      >
        <button
          type="button"
          aria-label={t("Archive")}
          className="group/archive opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
          style={{
            ...plain,
            ...chip,
            position: "absolute",
            // Over the turns' end, beside the figures.
            right: 14 + FIGURES_WIDTH + grid.gap - 6,
            top: "50%",
            width: 26,
            marginTop: -13,
            justifyContent: "center",
            transition: "opacity 120ms ease",
            ...(motion && { visibility: "hidden" }),
          }}
        >
          {/* What it is called, said while it is pointed at. It takes no
              click itself: the row under it still opens. */}
          <span
            className="hidden group-hover/archive:flex group-focus-visible/archive:flex group-data-[state=open]/archive:hidden"
            style={{
              ...chip,
              display: undefined,
              position: "absolute",
              right: "calc(100% + 5px)",
              padding: "0 9px",
              fontSize: 11,
              whiteSpace: "nowrap",
              pointerEvents: "none",
            }}
          >
            {t("Archive")}
          </span>
          <Archive size={13} />
        </button>
      </ArchiveMenu>
    </div>
  );
}
