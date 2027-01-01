// A quota window's readings, day by day: for a window of a day or longer,
// the share of it each day used; for a shorter one, the highest share any of
// its cycles reached that day. Days are the Mac's local calendar days.
import type { QuotaHistoryWindow } from "@agent-hud/protocol";
import { addDays } from "./model.ts";

export interface QuotaDay {
  start: number;
  end: number;
  /** The share of a long window the day used, or a short window's highest
   * reading that day; null where nothing was read. */
  value: number | null;
  /** How full the window stood: a long window's reading at the day's end
   * (or its last that day), a short window's highest. It colours the day. */
  level: number | null;
  /** Cycles that reset during the day, epoch ms. */
  resets: number[];
  /** Completed short cycles that reached 95% and touched this day or week. */
  ranOut: number;
}

/** A window lasting a day or more is read as what each day used of it. */
export const isLong = (window: QuotaHistoryWindow) =>
  (window.windowDurationSeconds ?? 0) >= 86_400;

/** The used share at `at` along a run of readings: the straight line between
 * the readings around it, the first or last reading beyond them. */
function usedAt(points: [number, number][], at: number): number {
  if (at <= points[0][0]) return points[0][1];
  const last = points[points.length - 1];
  if (at >= last[0]) return last[1];
  for (let i = 1; i < points.length; i++) {
    const [t1, u1] = points[i];
    if (at <= t1) {
      const [t0, u0] = points[i - 1];
      return t1 === t0 ? u1 : u0 + ((u1 - u0) * (at - t0)) / (t1 - t0);
    }
  }
  return last[1];
}

/** The window's `count` days from `first` (a local midnight), grouped into
 * weeks for a year so each column stays wide enough to read. */
export function quotaDays(
  window: QuotaHistoryWindow,
  first: number,
  count: number,
): QuotaDay[] {
  const byWeek = count > 120;
  const long = isLong(window);
  // Count short cycles directly in each column. Adding daily counts would
  // count a cycle that crossed midnight twice in the same week.
  const step = byWeek && !long ? 7 : 1;
  const days: QuotaDay[] = Array.from(
    { length: Math.ceil(count / step) },
    (_, index) => ({
      start: addDays(first, index * step),
      end: addDays(first, Math.min(count, (index + 1) * step)),
      value: null,
      level: null,
      resets: [],
      ranOut: 0,
    }),
  );
  const touching = (from: number, to: number) =>
    days.filter((day) => from < day.end && to > day.start);
  for (const reset of window.resets)
    for (const day of touching(reset, reset + 1)) day.resets.push(reset);
  if (long) {
    let previousStart = -Infinity;
    for (const run of window.segments) {
      if (!run.length) continue;
      const from = run[0][0];
      const to = run[run.length - 1][0];
      // A run that opens a cycle counts its first reading as spent since the
      // reset; one that continues from before the stretch does not.
      const opens = window.resets.some(
        (reset) =>
          reset > previousStart && reset <= from && from - reset < 86_400_000,
      );
      previousStart = from;
      for (const day of touching(from, to + 1)) {
        const begin = Math.max(day.start, from);
        const finish = Math.min(day.end, to);
        let spent = Math.max(0, usedAt(run, finish) - usedAt(run, begin));
        if (opens && from >= day.start && from < day.end) spent += run[0][1];
        day.value = (day.value ?? 0) + spent;
        day.level = Math.max(day.level ?? 0, usedAt(run, finish));
      }
    }
  } else {
    for (const cycle of window.cycles ?? [])
      for (const day of touching(cycle.start, cycle.end)) {
        day.value = Math.max(day.value ?? 0, cycle.used);
        if (cycle.used >= 95 && !cycle.current) day.ranOut++;
      }
    for (const run of window.segments)
      for (const [at, used] of run)
        for (const day of touching(at, at + 1))
          day.value = Math.max(day.value ?? 0, used);
  }
  for (const day of days) {
    if (day.value !== null) day.value = Math.min(100, day.value);
    if (!long) day.level = day.value;
  }
  return byWeek && long ? weekly(days) : days;
}

/** The most a window's days show, for folding quiet windows away. */
export const busiest = (days: QuotaDay[]) =>
  Math.max(0, ...days.map((day) => day.value ?? 0));

/** A long window's week is what its days used and how full it stood at
 * the week's end. */
function weekly(days: QuotaDay[]): QuotaDay[] {
  const weeks: QuotaDay[] = [];
  for (let index = 0; index < days.length; index += 7) {
    const part = days.slice(index, index + 7);
    const read = part.filter((day) => day.value !== null);
    const levels = part
      .map((day) => day.level)
      .filter((level): level is number => level !== null);
    weeks.push({
      start: part[0].start,
      end: part[part.length - 1].end,
      value: read.length
        ? Math.min(
            100,
            read.reduce((sum, day) => sum + (day.value ?? 0), 0),
          )
        : null,
      level: levels.at(-1) ?? null,
      resets: part.flatMap((day) => day.resets),
      ranOut: 0,
    });
  }
  return weeks;
}
