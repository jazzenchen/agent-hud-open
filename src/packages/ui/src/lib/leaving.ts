// How a row leaves a list, and comes into one. Its state is what the computer has answered: the row is struck through
// as the reader acts, stays struck while the answer is awaited, and is wiped out once it is there, or stands again as it
// was. The only waiting here is for a step already begun to be seen to its end. The look of each state is in global.css. Web Remote has the
// same file for its own list (agent-hud, remote-page/src/lib/leaving.ts).

/** How long each step takes, in milliseconds: the line drawn, a reason read, the row wiped, its height closed. */
export const TIMES = { draw: 280, say: 1000, wipe: 340, close: 240 };
/** The same for a reader who wants no motion: struck at once, then faded. */
const STILL_TIMES: typeof TIMES = { draw: 0, say: 1000, wipe: 200, close: 0 };
/** How far apart the rows that leave with another start, in milliseconds. */
export const APART = 40;
/** A row that left is kept out of a list that still names it, until the list has been without it for so long. */
const SETTLED = 3000;
/** The longest it is kept out: a list that names it still, means it. */
const KEPT_OUT = 30_000;

export type Phase =
  "drawing" | "waiting" | "saying" | "wiping" | "closing" | "undoing" | "gone";
/** What came of it: whether the row leaves, and what is said beside it first. */
export type Answer = { leaves: boolean; why?: string };

type Entry<T> = {
  item: T;
  phase: Phase;
  answer: Answer | null;
  /** How long after the row it goes with it starts. */
  late: number;
  /** Struck through: a row that is restored is only wiped. */
  struck: boolean;
  /** The row it stood under, and its place, for a list that no longer has it; -1 for one the list never had. */
  under: string | null;
  at: number;
  /** When it left, and since when the list is without it. */
  left: number;
  missing: number | null;
};

/** The step after `phase`; null for a row that stands again as it was. */
function after(phase: Phase, answer: Answer | null): Phase | null {
  const settled = () =>
    !answer
      ? "waiting"
      : !answer.leaves
        ? "undoing"
        : answer.why
          ? "saying"
          : "wiping";
  switch (phase) {
    case "drawing":
    case "waiting":
      return settled();
    case "saying":
      return "wiping";
    case "wiping":
      return "closing";
    case "closing":
      return "gone";
    default:
      return null;
  }
}

/** The steps that show the reason: it is read, then wiped with the row. */
const SAYS = new Set<Phase>(["saying", "wiping"]);

type Clock = {
  now: () => number;
  later: (run: () => void, ms: number) => void;
};
const CLOCK: Clock = {
  now: () => Date.now(),
  later: (run, ms) => void setTimeout(run, ms),
};

/** The rows of one list that are leaving it, have just left, or are about to come. */
export class Leaving<T> {
  #entries = new Map<string, Entry<T>>();
  #coming = new Set<string>();
  #left = new Map<string, T>();
  #listeners = new Set<() => void>();
  #keyOf: (item: T) => string;
  #still: () => boolean;
  #clock: Clock;
  #version = 0;

  constructor(
    keyOf: (item: T) => string,
    still: () => boolean = () => false,
    clock: Clock = CLOCK,
  ) {
    this.#keyOf = keyOf;
    this.#still = still;
    this.#clock = clock;
  }

  /** Changes with every step, for what draws it. */
  version = () => this.#version;
  subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };
  #changed() {
    this.#version += 1;
    for (const listener of this.#listeners) listener();
  }

  /** `item` of `list` is to leave it, the answer being awaited: struck through, unless it is only restored. */
  start(item: T, list: T[], { struck = true, late = 0 } = {}) {
    const key = this.#keyOf(item);
    const at = list.findIndex((each) => this.#keyOf(each) === key);
    const under = at > 0 ? this.#keyOf(list[at - 1]) : null;
    this.#coming.delete(key);
    const entry: Entry<T> = {
      item,
      phase: struck ? "drawing" : "waiting",
      answer: null,
      late,
      struck,
      under,
      at,
      left: 0,
      missing: at < 0 ? this.#clock.now() : null,
    };
    this.#entries.set(key, entry);
    if (struck) this.#timed(key, entry, this.#times().draw + late);
    this.#changed();
  }

  /** The answer for the row `key`. A line that is still being drawn is drawn to its end first. */
  answer(key: string, answer: Answer) {
    const entry = this.#entries.get(key);
    if (!entry || entry.answer) return;
    entry.answer = answer;
    if (entry.phase === "waiting") this.#step(key, entry);
  }

  #times = () => (this.#still() ? STILL_TIMES : TIMES);
  #timed(key: string, entry: Entry<T>, ms: number) {
    // A row started anew since has steps of its own.
    this.#clock.later(
      () => this.#entries.get(key) === entry && this.#step(key, entry),
      ms,
    );
  }
  #step(key: string, entry: Entry<T>) {
    const next = after(entry.phase, entry.answer);
    if (!next || (next === "undoing" && !entry.struck))
      this.#entries.delete(key);
    else {
      entry.phase = next;
      const times = this.#times();
      const lasts = {
        saying: times.say,
        wiping: times.wipe,
        closing: times.close,
        undoing: times.draw,
      }[next as string];
      if (lasts !== undefined) this.#timed(key, entry, lasts);
      if (next === "gone") {
        this.#left.set(key, entry.item);
        entry.left = this.#clock.now();
        this.#clock.later(() => this.#forget(key, entry), SETTLED);
      }
    }
    this.#changed();
  }

  /** Forgets a row that left, once the list has been without it for a while, or means to show it again. */
  #forget(key: string, entry: Entry<T>) {
    if (this.#entries.get(key) !== entry) return;
    const now = this.#clock.now();
    const without = entry.missing === null ? 0 : now - entry.missing;
    if (without < SETTLED && now - entry.left < KEPT_OUT) {
      this.#clock.later(
        () => this.#forget(key, entry),
        Math.max(SETTLED - without, 1),
      );
      return;
    }
    this.#entries.delete(key);
    this.#changed();
  }

  /** The list as it is read now, so that a row that left is known to be out of it. */
  seen(list: T[]) {
    if (!this.#entries.size) return;
    const keys = new Set(list.map(this.#keyOf));
    for (const [key, entry] of this.#entries) {
      if (keys.has(key)) entry.missing = null;
      else entry.missing ??= this.#clock.now();
    }
  }

  /** `list` as it is shown: a row that is leaving keeps its place whatever the list says, one that left is out of it. */
  shown(list: T[]): T[] {
    if (!this.#entries.size) return list;
    const rows = list.filter(
      (item) => this.#entries.get(this.#keyOf(item))?.phase !== "gone",
    );
    const keys = new Set(rows.map(this.#keyOf));
    for (const [key, entry] of this.#entries) {
      if (entry.phase === "gone" || entry.at < 0 || keys.has(key)) continue;
      const under = rows.findIndex((item) => this.#keyOf(item) === entry.under);
      rows.splice(
        under >= 0 ? under + 1 : Math.min(entry.at, rows.length),
        0,
        entry.item,
      );
      keys.add(key);
    }
    return rows;
  }

  /** How the row `key` stands: nothing for one that is not leaving. */
  of(key: string): Motion | undefined {
    const entry = this.#entries.get(key);
    return (
      entry && {
        phase: entry.phase,
        struck: entry.struck,
        late: entry.late,
        why: SAYS.has(entry.phase) ? entry.answer?.why : undefined,
      }
    );
  }

  /** The rows that left from here while the page was open, for a list that would order itself anew without them. */
  left = () => [...this.#left.values()];

  /** The row `key` is about to come into the list: it is written there as it does. */
  expect(key: string) {
    this.#entries.delete(key);
    this.#left.delete(key);
    this.#coming.add(key);
    this.#clock.later(() => this.#coming.delete(key), KEPT_OUT);
    this.#changed();
  }
  /** Whether a row that appears now was expected; it is so once. */
  comes = (key: string) => this.#coming.has(key);
  came(key: string) {
    this.#coming.delete(key);
  }
}

export type Motion = {
  phase: Phase;
  struck: boolean;
  late: number;
  why?: string;
};
