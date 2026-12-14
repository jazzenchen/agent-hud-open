import type { CSSProperties, ReactNode } from "react";
import type { Session, SessionDetail } from "@agent-hud/protocol";
import {
  age,
  dateFormat,
  locale,
  moneyAmount,
  translate,
  type Language,
} from "@agent-hud/ui/format";
import {
  lastMessageTime,
  isPartial,
  type ListMoney,
  type TokenKindName,
} from "../lib/sessions";
import {
  themeFor as statsTheme,
  type StatsTheme,
} from "../statistics/StatsTheme";
export {
  moneyHelp,
  isPartial,
  sessionMoney,
  type ListMoney,
} from "../lib/sessions";
export {
  compact,
  integer,
  kindLabel,
  number as numeric,
  truncate as clipped,
} from "../statistics/StatsTheme";

export type Arrangement = "day" | "active" | "archived";
export type Entry = SessionDetail["turns"][number];

/** The Statistics window's colours, and the Sessions page's own. */
export interface Theme extends StatsTheme {
  input: string;
  output: string;
  cache: string;
  cacheWrite: string;
  reasoning: string;
  /** The cost bars and their key. */
  accent: string;
  /** A context near its limit; a cache sent again. */
  warning: string;
  /** Where the client compacted the conversation. */
  compaction: string;
  /** A link: Reveal log. */
  action: string;
  /** A picked column behind the bars. */
  pick: string;
  /** A card's colour as one solid, for halos behind chart labels. */
  surface: string;
}

export const ALL = "__all__";
export const earlier = Number.NEGATIVE_INFINITY;

/** What a session's calls would cost at API list prices, in the currency its API is priced in; always an estimate. A partial one, which leaves some calls out, ends in "+". */
export const cost = (
  value: number | null,
  language: Language,
  partial = false,
  currency = "USD",
) =>
  value === null
    ? "—"
    : value === 0 && !partial
      ? // Calls to a model on this computer cost nothing.
        translate(language, "Free")
      : `≈${moneyAmount(value, currency, language)}${partial ? "+" : ""}`;

/** `money` as a cost, "+" when some calls are left out. */
export const moneyText = (money: ListMoney, language: Language) =>
  cost(money.value, language, isPartial(money), money.currency);

/** The locale the page's dates and times are written in: English's
 * day-month order and 24-hour clock, else the language's own. */
export const dateLocale = (language: Language) =>
  language === "en" ? "en-GB" : locale(language);

export const row: CSSProperties = {
  display: "flex",
  alignItems: "center",
  minWidth: 0,
  gap: 8,
};

export const plain: CSSProperties = {
  padding: 0,
  border: 0,
  borderRadius: 0,
  background: "transparent",
  color: "inherit",
  textAlign: "left",
  font: "inherit",
  cursor: "pointer",
};

/** The Sessions page's colours in the window's look (`light`, App's theme), as Open's `Theme.forScheme`, for text in `language`. */
export function themeFor(light: boolean, language: Language): Theme {
  const base = statsTheme(light, language);
  return light
    ? {
        ...base,
        input: "#398ad6",
        output: "#c26e12",
        cache: "#00a091",
        cacheWrite: "#9470cd",
        reasoning: "#c35f92",
        accent: "#1f9d55",
        warning: "#b7791f",
        compaction: "#d97706",
        action: "#0a6cdf",
        pick: "rgba(0,0,0,.05)",
        surface: "#fff",
      }
    : {
        ...base,
        input: "#6db0f4",
        output: "#e29858",
        cache: "#31c3b5",
        cacheWrite: "#b699eb",
        reasoning: "#e38ab5",
        accent: "#4ade80",
        warning: "#eab308",
        compaction: "#f59e0b",
        action: "#0a84ff",
        pick: "rgba(255,255,255,.07)",
        surface: "#333",
      };
}

/** A kind's colour on the page (Open's `Theme.kind`). */
export function kindColor(theme: Theme, kind: TokenKindName): string {
  return kind === "cacheRead" ? theme.cache : theme[kind];
}

export function card(theme: Theme, padding = "12px 14px"): CSSProperties {
  return {
    borderRadius: 10,
    border: `1px solid ${theme.border}`,
    boxShadow: "none",
    padding,
    gap: 8,
    minWidth: 0,
    color: "inherit",
    background: `var(--statistics-card, ${theme.card})`,
  };
}

export function dayStart(at: number) {
  const date = new Date(at);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/** How long ago the session's last message was written ("2h ago"). */
export function sinceLabel(session: Session, now: number, language: Language) {
  const at = Date.parse(lastMessageTime(session));
  return Number.isFinite(at) ? age((now - at) / 1000, language) : "—";
}

/** A row's status line (Open's `SessionCard.status`): the turns, the time. */
export function statusLine(
  session: Session,
  now: number,
  language: Language,
): string {
  const turns =
    session.turnCount != null && session.turnCount > 0
      ? translate(language, "{{count}} turns", { count: session.turnCount })
      : null;
  return [turns, sinceLabel(session, now, language)]
    .filter(Boolean)
    .join(" · ");
}

export function titleForDay(day: number, today: number, language: Language) {
  if (day === earlier) return translate(language, "Earlier");
  if (day === today) return translate(language, "Today");
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (day === yesterday.getTime()) return translate(language, "Yesterday");
  return dateFormat(dateLocale(language), {
    weekday: "long",
    month: "long",
    day: "numeric",
  }).format(new Date(day));
}

export function timeLabel(at: string, language: Language) {
  const time = Date.parse(at);
  return Number.isFinite(time)
    ? dateFormat(dateLocale(language), {
        weekday: "short",
        hour: "2-digit",
        minute: "2-digit",
        hour12: false,
      }).format(new Date(time))
    : "—";
}

export function durationLabel(
  startMs: number,
  endMs: number,
  language: Language,
): string {
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs < startMs)
    return "—";
  const seconds = Math.max(0, Math.round((endMs - startMs) / 1000));
  if (seconds < 60) return translate(language, "{{seconds}}s", { seconds });
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return translate(language, "{{minutes}}m", { minutes });
  const hours = Math.floor(minutes / 60);
  const remMin = minutes % 60;
  return remMin > 0
    ? translate(language, "{{hours}}h {{minutes}}m", {
        hours,
        minutes: remMin,
      })
    : translate(language, "{{hours}}h", { hours });
}

export function projectName(path: string | null, language: Language) {
  return path
    ? path
        .replace(/[\\/]+$/, "")
        .split(/[\\/]/)
        .at(-1) || path
    : translate(language, "Unassigned");
}

export function Missing({
  theme,
  title = "This field is not included in the session data.",
}: {
  theme: Theme;
  title?: string;
}) {
  return (
    <span title={title} style={{ color: theme.secondary }}>
      —
    </span>
  );
}

/** A card's title line: its name, and on the right what it measures or a control. */
export function CardTitle({
  title,
  right,
  theme,
}: {
  title: ReactNode;
  right?: ReactNode;
  theme: Theme;
}) {
  return (
    <div style={{ ...row, justifyContent: "space-between", minHeight: 22 }}>
      <strong style={{ fontSize: 13, fontWeight: 600 }}>{title}</strong>
      {right != null && (
        <span style={{ color: theme.secondary, fontSize: 11, ...row, gap: 8 }}>
          {right}
        </span>
      )}
    </div>
  );
}

export function ColorKey({
  color,
  children,
}: {
  color: string;
  children: ReactNode;
}) {
  return (
    <span style={{ ...row, display: "inline-flex", gap: 5 }}>
      <span
        aria-hidden="true"
        style={{
          width: 7,
          height: 7,
          borderRadius: 2,
          background: color,
          flexShrink: 0,
        }}
      />
      {children}
    </span>
  );
}
