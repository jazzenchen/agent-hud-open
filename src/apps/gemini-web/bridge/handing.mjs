// The messages the bridge handed to a page, until their turn begins (`turns.mjs`) or they end. Each goes with the time
// it must go in by, which the page keeps to (`content.js`); the bridge gives up on it well after that. Handing one
// writes what is owed first (`pending.mjs`), so a bridge taking over knows a page may still have it.

/** The page puts a handed message in within this, or never (the deadline it is given). */
export const PAGE_MS = 5 * 60_000;
/** A handed message whose turn never began ends as failed, well after the page's deadline passed. */
export const HANDED_MS = 10 * 60_000;

export function handing({ taken, send, end, keep, log, now }) {
  const handed = new Map(); // conversation -> { id, since, text, first }: a message a page may have, its turn not begun

  return {
    handed,
    /** Hands a taken message to the page, with the time it must go in by; one the page cannot be sent ends at once. */
    hand(session, message) {
      const since = now();
      try {
        taken.add(message.id, session, "handed", since);
      } catch {
        // A successor would read it as never handed and end it at once, while a page could still put it in.
        log("owed-unwritten", { session, message: message.id });
        end(session, message.id, "error");
        return;
      }
      const { id, text, first } = message;
      handed.set(session, { id, since, text, first });
      const deadline = since + PAGE_MS;
      const words = { id, text };
      if (send({ type: "deliver", session, message: words, deadline })) return;
      handed.delete(session);
      end(session, id, "error");
    },
    /** A message an ended bridge handed to a page that may still put it in: it waits here as handed. */
    adopt({ session, id, since }) {
      if (handed.has(session)) return false;
      handed.set(session, { id, since, text: undefined });
      return true;
    },
    /** The page could not put a handed message to Gemini, or dropped it past its deadline. */
    failed(message) {
      if (handed.get(message.session)?.id !== message.message) return;
      handed.delete(message.session);
      end(message.session, message.message, "error");
      log("deliver-failed", {
        session: message.session,
        message: message.message,
      });
    },
    /** No tab could take a handed message as it came (its conversation stopped being ready on the way): no page
     * has it, so it waits, cleared to go, for the next moment its conversation can take one. */
    unrouted(message) {
      const given = handed.get(message.session);
      if (given?.id !== message.message || typeof given.text !== "string")
        return;
      handed.delete(message.session);
      const first = given.first ?? now();
      keep.clear(message.session, given.id, given.text, first);
      log("deliver-unrouted", { session: message.session, message: given.id });
    },
    /** Gives up on what no page put in in time. */
    expire() {
      for (const [session, { id, since }] of handed) {
        if (now() - since <= HANDED_MS) continue;
        handed.delete(session);
        send({ type: "cancel", session, message: id });
        end(session, id, "error");
        log("deliver-timeout", { session, message: id });
      }
    },
  };
}
