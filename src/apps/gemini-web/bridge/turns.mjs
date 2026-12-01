// The turns of each conversation as the page tells them, recorded where Agent HUD reads them (through `outbox.mjs`).
// Each turn is kept by its own id, so two tabs of one conversation can each run one: the end of either settles only
// that turn (with the message it was handed, if any), and the bridge hands the conversation no message while any runs.
// What a message's turn settles is settled only once its record is on disk. A turn still running long after any page
// would have ended it (its tab went without a word) is ended here.
import { valid } from "./mailbox.mjs";
import { OWN_WORDS, record } from "./records.mjs";

/** The page ends a turn it watched for 30 minutes: one running five minutes past that has no page watching it. */
const TURN_MS = 35 * 60_000;

const text = (value, max) =>
  typeof value === "string" && value.trim()
    ? value.trim().slice(0, max)
    : undefined;

export function turnBook({ out, named, now, handed, settled }) {
  const turns = new Map(); // conversation -> Map(turn id -> { startedAtMs, delivered, prompt })

  /** Message `delivered` began or ended a turn: it is no longer on its way, and no longer owed once that is written. */
  function given(session, delivered) {
    if (!delivered) return undefined;
    if (handed.get(session)?.id === delivered) handed.delete(session);
    return () => settled(delivered);
  }

  function started(session, turn, delivered, at) {
    // The words that began the turn: the message's own for one Agent HUD handed over, which is how it tells the turn
    // its message began; a mark for the person's, whose words the bridge never keeps.
    let prompt = OWN_WORDS;
    if (delivered) {
      const handing = handed.get(session);
      prompt = handing?.id === delivered ? handing.text : undefined;
    }
    const done = given(session, delivered);
    if (!turns.has(session)) turns.set(session, new Map());
    turns.get(session).set(turn, { startedAtMs: at, delivered, prompt });
    out.put(
      session,
      record({
        session,
        turn,
        state: "running",
        startedAtMs: at,
        observedAtMs: at,
        delivered,
        prompt,
        ...named(session),
      }),
      done,
    );
  }

  function finished(message, delivered, at) {
    const { session } = message;
    const running = turns.get(session);
    const known = running?.get(message.turn);
    if (known) {
      running.delete(message.turn);
      if (!running.size) turns.delete(session);
    } else if (running?.size && !delivered) {
      // A turn this bridge never saw begin, while another of this conversation runs: its end changes nothing.
      return;
    }
    const current = known ?? {
      startedAtMs: at,
      delivered,
      prompt: delivered ? undefined : OWN_WORDS,
    };
    // A message's turn that began before this bridge heard of it (under the one before) is settled at its end.
    const done = known ? undefined : given(session, current.delivered);
    const completed = message.phase === "completed";
    out.put(
      session,
      record({
        session,
        turn: message.turn,
        state: completed ? "completed" : "ended",
        startedAtMs: current.startedAtMs,
        observedAtMs: at,
        delivered: current.delivered,
        prompt: current.prompt,
        stopReason: completed
          ? undefined
          : message.reason === "aborted"
            ? "aborted"
            : "error",
        // The reply's words stay only for a turn another agent's message began: what the plane back reads.
        message:
          completed && current.delivered && typeof message.reply === "string"
            ? message.reply
            : undefined,
        ...named(session),
      }),
      done,
    );
    return current.delivered;
  }

  return {
    has: (session) => Boolean(turns.get(session)?.size),
    turn(message) {
      if (!valid(message.session) || !text(message.turn, 128)) return;
      const delivered = valid(message.delivered)
        ? message.delivered
        : undefined;
      if (message.phase === "started") {
        started(message.session, message.turn, delivered, now());
        return delivered;
      }
      return finished(message, delivered, now());
    },
    /** Ends the turns no page can still be watching. */
    reap() {
      for (const [session, running] of turns)
        for (const [turn, known] of running)
          if (now() - known.startedAtMs > TURN_MS)
            finished(
              { session, turn, phase: "ended", reason: "error" },
              known.delivered,
              now(),
            );
    },
  };
}
