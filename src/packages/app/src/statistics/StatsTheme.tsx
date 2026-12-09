import { useEffect, useRef, useState, type CSSProperties } from "react";
import { vendorKey } from "@agent-hud/hud/model";
import type { StatisticsTokenKind } from "@agent-hud/protocol";
import { tokenKindOrder } from "../lib/sessions";
import {
  dateFormat,
  locale,
  numberFormat,
  tokensShort,
  translate,
  type Language,
} from "@agent-hud/ui/format";

export interface StatsTheme {
  light: boolean;
  language: Language;
  text: string;
  secondary: string;
  tertiary: string;
  ground: string;
  card: string;
  border: string;
  divider: string;
  track: string;
  segment: string;
  selected: string;
}

export const kinds: StatisticsTokenKind[] = [...tokenKindOrder];
export const freshKinds = kinds.filter((kind) => kind !== "cacheRead");
export const kindLabels: Record<StatisticsTokenKind, string> = {
  input: "Input",
  output: "Output",
  reasoning: "Reasoning",
  cacheWrite: "Cache write",
  cacheRead: "Cache read",
};
/** A token kind's name in `language`. */
export function kindLabel(
  kind: StatisticsTokenKind,
  lang: Language = "en",
): string {
  switch (kind) {
    case "input":
      return translate(lang, "Input");
    case "output":
      return translate(lang, "Output");
    case "reasoning":
      return translate(lang, "Reasoning");
    case "cacheWrite":
      return translate(lang, "Cache write");
    case "cacheRead":
      return translate(lang, "Cache read");
  }
}

const palette = [
  "#c084fc",
  "#60a5fa",
  "#2dd4bf",
  "#fb923c",
  "#f472b6",
  "#a3e635",
];

/** TokenFormat.short: "48k", "1.3k", "2.4M". */
export const compact = tokensShort;

export const integer = (value: number) => numberFormat("en").format(value);

export const row: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 6,
  minWidth: 0,
};

export const truncate: CSSProperties = {
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  minWidth: 0,
};

export const number: CSSProperties = {
  fontVariantNumeric: "tabular-nums",
  whiteSpace: "nowrap",
};

export const plain: CSSProperties = {
  background: "transparent",
  color: "inherit",
  border: 0,
  padding: 0,
  font: "inherit",
  textAlign: "left",
  cursor: "pointer",
};

export const card = (theme: StatsTheme): CSSProperties => ({
  borderRadius: 10,
  border: `1px solid ${theme.border}`,
  background: `var(--statistics-card, ${theme.card})`,
  boxShadow: "none",
  color: "inherit",
  padding: "12px 14px",
  gap: 10,
  minWidth: 0,
});

/**
 * A box raised off the page, such as a hover card (Open's `raisedBox`): the
 * window's ground, opaque, with the card border, a shadow and the page's ink.
 * It names its own colours because it is drawn outside the page, where it
 * would otherwise inherit the document's.
 */
export const raisedCard = (theme: StatsTheme): CSSProperties => ({
  display: "grid",
  gap: 5,
  padding: 10,
  borderRadius: 8,
  border: `1px solid ${theme.border}`,
  background: theme.ground,
  color: theme.text,
  boxShadow: "0 2px 12px rgba(0,0,0,.2)",
  zIndex: 50,
  pointerEvents: "none",
});

export function themeFor(light: boolean, lang: Language = "en"): StatsTheme {
  return light
    ? {
        light,
        language: lang,
        // A see-through window on a Mac turns these to the dark look's as
        // its transparency rises, and one on Windows strengthens them
        // (global.css); a canvas reads them through `paintable`.
        ground: "var(--statistics-raised, #f5f5f7)",
        text: "var(--statistics-text, #1d1d1f)",
        secondary: "var(--statistics-secondary, #6e6e73)",
        tertiary: "var(--statistics-tertiary, #8e8e93)",
        card: "#fff",
        border: "var(--statistics-border, rgba(0,0,0,.06))",
        divider: "var(--statistics-divider, rgba(0,0,0,.08))",
        track: "var(--statistics-track, rgba(0,0,0,.10))",
        segment: "var(--statistics-segment, rgba(0,0,0,.08))",
        // A see-through window lightens it (global.css).
        selected: "var(--statistics-selected, #fff)",
      }
    : {
        light,
        language: lang,
        ground: "#282828",
        text: "#f5f5f7",
        // A see-through window on Windows strengthens these (global.css).
        secondary: "var(--statistics-secondary, #98989d)",
        tertiary: "var(--statistics-tertiary, #6e6e73)",
        card: "rgba(255,255,255,.05)",
        border: "var(--statistics-border, rgba(255,255,255,.12))",
        divider: "var(--statistics-divider, rgba(255,255,255,.10))",
        track: "var(--statistics-track, rgba(255,255,255,.12))",
        segment: "var(--statistics-segment, rgba(255,255,255,.08))",
        selected: "var(--statistics-selected, rgba(255,255,255,.24))",
      };
}

/** `color` as a canvas can take it: a `var(--name, fallback)` is read off
 * `node`'s computed style, or its fallback when unset. */
export function paintable(color: string, node: Element | null): string {
  const match = /^var\((--[\w-]+),\s*(.+)\)$/.exec(color);
  if (!match) return color;
  const value = node
    ? getComputedStyle(node).getPropertyValue(match[1]).trim()
    : "";
  return value || match[2].trim();
}

export function dimensionsLabel(
  selected: StatisticsTokenKind[],
  language: Language,
) {
  if (selected.length === kinds.length)
    return translate(language, "All tokens");
  if (selected.length === freshKinds.length && !selected.includes("cacheRead"))
    return translate(language, "Excl. cache reads");
  return kinds
    .filter((kind) => selected.includes(kind))
    .map((kind) => kindLabel(kind, language))
    .join(" + ");
}

/** Each agent's own colour, its maker's: the agent cards' accent and the
 * share donut's slice. Undefined for an agent with no colour of its own. */
export function agentAccent(id: string): string | undefined {
  return (
    {
      claude: "#d18b68",
      openai: "#10a37f",
      google: "#8e75ff",
      antigravity: "#8e75ff",
      cursor: "#a4a4a9",
      deepseek: "#5366e9",
      zai: "#3b82f6",
      minimax: "#ec4899",
      "minimax-code": "#ec4899",
      kimi: "#6366f1",
      github: "#a855f7",
      qwen: "#615ced",
    } as Record<string, string>
  )[vendorKey(id)];
}

export function modelColor(id: string) {
  let hash = 0;
  for (const char of id) hash = ((hash << 5) - hash + char.charCodeAt(0)) | 0;
  return palette[(hash >>> 0) % palette.length];
}

/** The days of the week in `language`, Monday first ("Mon" in English). */
export function weekdays(
  language: Language,
  width: "short" | "narrow" = "short",
): string[] {
  const format = dateFormat(locale(language), {
    weekday: width,
    timeZone: "UTC",
  });
  // 1 January 2024 was a Monday.
  return Array.from({ length: 7 }, (_, day) =>
    format.format(new Date(Date.UTC(2024, 0, 1 + day))),
  );
}

export function dateLabel(
  at: string | number,
  timeZone: string,
  language: Language,
) {
  return dateFormat(language === "en" ? "en-GB" : locale(language), {
    timeZone,
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(new Date(at));
}

export function useAnimatedNumber(target: number, duration = 220): number {
  const [current, setCurrent] = useState(target);
  const currentRef = useRef(target);

  useEffect(() => {
    const from = currentRef.current;
    if (
      from === target ||
      matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      currentRef.current = target;
      setCurrent(target);
      return;
    }
    const start = performance.now();
    let frame = 0;
    const step = (now: number) => {
      const elapsed = now - start;
      const t = Math.min(1, Math.max(0, elapsed / duration));
      const eased = 1 - Math.pow(1 - t, 3);
      const next = from + (target - from) * eased;
      currentRef.current = next;
      setCurrent(t >= 1 ? target : Math.round(next));
      if (t < 1) {
        frame = requestAnimationFrame(step);
      }
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [target, duration]);

  return current;
}
