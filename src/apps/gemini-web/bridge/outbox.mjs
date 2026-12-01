// Every turn record of a conversation goes out through here to where Agent HUD reads it (`records.mjs`). Agent HUD
// keeps one observation a conversation and reads a delivered message's answer from it (`messaging::flights`; Gemini
// Web has no transcript to find it in later), so a record that settles a delivered message stands alone LINGER_MS
// before a later record of that conversation replaces it: later ones wait in order meanwhile, and of several in a row
// that settle nothing only the newest is kept. A record that could not be written is written on a later flush, and
// whoever waits on one (`done`) hears of it only once it is on disk.

/** How long a record that settles a delivered message stands alone: Agent HUD reads records as they change. */
export const LINGER_MS = 10_000;

const settles = (value) =>
  Boolean(value.delivered) && value.state !== "running";

export function outbox({
  records,
  now,
  log = () => {},
  linger = LINGER_MS,
  earlier = [],
}) {
  const standing = new Map(); // conversation -> until when its settling record stands alone
  const queues = new Map(); // conversation -> [{ value, done }], oldest first
  /** A settling record that a bridge before this one wrote moments ago, and may have ended right after, stands its
   * time still. */
  function stand(earlier) {
    for (const { session, value, written } of earlier ?? []) {
      const until = written + linger;
      if (
        settles(value) &&
        until > now() &&
        until > (standing.get(session) ?? 0)
      )
        standing.set(session, until);
    }
  }
  stand(earlier);

  /** Writes it now; false when it could not be written. */
  function write(session, { value, done }) {
    try {
      records.put(value);
    } catch (error) {
      log("record-unwritten", {
        session,
        error: String(error?.message ?? error),
      });
      return false;
    }
    if (settles(value)) standing.set(session, now() + linger);
    done?.();
    return true;
  }

  function stands(session) {
    const until = standing.get(session);
    if (until === undefined) return false;
    if (until > now()) return true;
    standing.delete(session);
    return false;
  }

  return {
    stand,
    /** The record goes out now, or once those before it went; `done` runs once it is written. */
    put(session, value, done) {
      const entry = { value, done };
      const queue = queues.get(session);
      if (!queue && !stands(session)) {
        if (!write(session, entry)) queues.set(session, [entry]);
        return;
      }
      const list = queue ?? [];
      const last = list.at(-1);
      // Each record that settles nothing says only how the conversation is now: the newest of a row is enough.
      if (
        last &&
        !settles(last.value) &&
        !last.done &&
        !settles(value) &&
        !done
      )
        list[list.length - 1] = entry;
      else list.push(entry);
      queues.set(session, list);
    },
    /** Writes what waits for each conversation whose settling record stood its time. */
    flush() {
      for (const [session, queue] of queues) {
        while (queue.length && !stands(session)) {
          if (!write(session, queue[0])) break;
          queue.shift();
        }
        if (!queue.length) queues.delete(session);
      }
    },
    /** Whether a record of the conversation stands alone or waits: no message goes to it meanwhile. */
    busy: (session) => stands(session) || queues.has(session),
  };
}
