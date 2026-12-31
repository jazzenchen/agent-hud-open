/** An answer to a panel query: the query it answers (`key`: its parameters
 * and Core's revision; `base`: its parameters alone) and the order in which
 * that query was asked. */
export interface PanelAnswer<T> {
  key: string;
  base: string;
  order: number;
  data: T | null;
  error: string | null;
}

export const noAnswer: PanelAnswer<never> = {
  key: "",
  base: "",
  order: 0,
  data: null,
  error: null,
};

/** What a panel shows for the query `key`: its answer, else, until that
 * comes, the last answer to the same parameters at an earlier revision:
 * `last`, the last one any panel had, else its own. Core moves its revision
 * on with every read that changes usage, every 2 s while logs are indexed; a
 * section that showed only the current revision's answer would go blank each
 * time, and stay blank while answers take longer than that. Two panels asking
 * the same question show the same answer, whichever of them asked the query
 * that answered. */
export function shownAnswer<T>(
  answer: PanelAnswer<T>,
  key: string,
  base: string,
  last?: T,
): { data: T | null; error: string | null } {
  if (answer.key === key) return { data: answer.data, error: answer.error };
  return {
    data: last ?? (answer.base === base ? answer.data : null),
    error: null,
  };
}

/** The answer kept when `next` comes: an answer to a query asked later
 * replaces it; one to a query asked earlier that comes late does not. */
export function settled<T>(
  current: PanelAnswer<T>,
  next: PanelAnswer<T>,
): PanelAnswer<T> {
  return next.order < current.order ? current : next;
}

/** Whether a resolved query may update the shared `latest` fallback for its
 * question (`base`): a newer Core epoch supersedes an older epoch (e.g. after
 * an `EngineClient` respawn resets revision to 0), and within the same epoch
 * an older request sequence must never overwrite a newer settled answer. */
export function canReplaceLatest(
  current: { epoch: number; seq: number } | undefined,
  next: { epoch: number; seq: number },
): boolean {
  if (!current) return true;
  if (next.epoch !== current.epoch) return next.epoch > current.epoch;
  return next.seq >= current.seq;
}

export interface MethodEpochState {
  epoch: number;
  maxRevision: number | undefined;
  mounted: number;
  wasEmpty: boolean;
}

export interface ReaderRevisionStamp {
  epoch: number;
  revision: number;
}

/** Advances a query method's epoch once when a numeric Core revision rolls
 * backward (such as `EngineClient` respawning a fresh Core at revision 0),
 * letting sibling mounted readers adopt the new epoch without double-bumping
 * or mistaking a deferred `MeasuringCopy` render for a restart. */
export function observeMethodRevision(
  state: MethodEpochState,
  revision: number | string | undefined,
  previous: ReaderRevisionStamp | undefined,
): {
  state: MethodEpochState;
  activeEpoch: number;
  stamp: ReaderRevisionStamp | undefined;
  bumped: boolean;
} {
  if (typeof revision !== "number" || !Number.isFinite(revision)) {
    return {
      state: state.wasEmpty ? { ...state, wasEmpty: false } : state,
      activeEpoch: state.epoch,
      stamp: previous,
      bumped: false,
    };
  }
  if (previous && previous.epoch < state.epoch) {
    if (
      revision === previous.revision &&
      (state.maxRevision === undefined || revision > state.maxRevision)
    ) {
      return {
        state,
        activeEpoch: previous.epoch,
        stamp: previous,
        bumped: false,
      };
    }
    return {
      state: {
        ...state,
        maxRevision:
          state.maxRevision === undefined
            ? revision
            : Math.max(state.maxRevision, revision),
        wasEmpty: false,
      },
      activeEpoch: state.epoch,
      stamp: { epoch: state.epoch, revision },
      bumped: false,
    };
  }
  const instanceRolledBack =
    previous !== undefined &&
    previous.epoch === state.epoch &&
    revision < previous.revision;
  const remountedAfterReset =
    previous === undefined &&
    state.wasEmpty &&
    state.maxRevision !== undefined &&
    revision < state.maxRevision;
  if (instanceRolledBack || remountedAfterReset) {
    const nextEpoch = state.epoch + 1;
    return {
      state: {
        epoch: nextEpoch,
        maxRevision: revision,
        mounted: state.mounted,
        wasEmpty: false,
      },
      activeEpoch: nextEpoch,
      stamp: { epoch: nextEpoch, revision },
      bumped: true,
    };
  }
  return {
    state: {
      epoch: state.epoch,
      maxRevision:
        state.maxRevision === undefined
          ? revision
          : Math.max(state.maxRevision, revision),
      mounted: state.mounted,
      wasEmpty: false,
    },
    activeEpoch: state.epoch,
    stamp: { epoch: state.epoch, revision },
    bumped: false,
  };
}

/** Inserts `entry` into a bounded query cache and clears it on rejection only
 * when `cache` still points to `entry` (never evicting a newer replacement for
 * the same key after LRU eviction). */
export function rememberCachedQuery<T extends { promise: Promise<unknown> }>(
  cache: Map<string, T>,
  key: string,
  entry: T,
  maxEntries = 32,
): void {
  cache.set(key, entry);
  while (cache.size > maxEntries) cache.delete(cache.keys().next().value!);
  entry.promise.catch(() => {
    if (cache.get(key) === entry) cache.delete(key);
  });
}
