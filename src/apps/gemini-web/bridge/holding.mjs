// Another agent's words that look secret (`redact.mjs`), held until the person decides on a page of their
// conversation, and messages cleared to go (let go by the person, or handed when no tab could take them) that wait for
// their conversation to take one. Each page shows a held message once; one that waited past its time ends as stopped.
export function holding({ send, end, became, reply, log, now, heldMs }) {
  const held = new Map(); // message id -> { session, text, findings, since, released }

  /** Shows a held message on the pages holding its conversation; one that cannot be sent ends at once. */
  function show(id) {
    const { session, text, findings } = held.get(id);
    const message = { id, text };
    if (send({ type: "held", session, message, findings })) return;
    held.delete(id);
    end(session, id, "error");
  }

  return {
    /** Holds `message`, taken for `session`, for the person's word on what in it looks secret. */
    hold(session, message, findings) {
      const since = now();
      held.set(message.id, { session, text: message.text, findings, since });
      became(message.id, session, "held");
      const rules = findings.map((finding) => finding.rule);
      log("held", { session, message: message.id, rules });
      show(message.id);
    },
    /** A message no page has waits, cleared to go, for the next moment its conversation can take one: its time
     * here counts from `since`, the first time it was kept here. */
    clear(session, id, text, since = now()) {
      held.set(id, { session, text, findings: [], since, released: true });
      became(id, session, "held");
    },
    /** The next message of `session` cleared to go, kept here no longer: `{ id, text, first }`, `first` being
     * when it was first kept here, else undefined. */
    next(session) {
      for (const [id, kept] of held) {
        if (kept.session !== session || !kept.released) continue;
        held.delete(id);
        return { id, text: kept.text, first: kept.since };
      }
      return undefined;
    },
    /** Whether a message of `session` is kept here: nothing new is taken for it meanwhile. */
    has: (session) =>
      [...held.values()].some((kept) => kept.session === session),
    /** A tab began holding these conversations: their held messages are shown on it too. */
    replay(message) {
      const sessions = new Set(
        Array.isArray(message.sessions) ? message.sessions : [],
      );
      for (const [id, kept] of held)
        if (sessions.has(kept.session) && !kept.released) show(id);
    },
    /** The person's word on a held message: it goes once its conversation can take it, or it goes unanswered. */
    decide(message) {
      const kept = held.get(message.message);
      if (!kept || kept.session !== message.session || kept.released)
        return reply(message.rid, { ok: false, error: "No such held message" });
      const release = message.type === "release";
      if (release) kept.released = true;
      else {
        held.delete(message.message);
        end(kept.session, message.message, "aborted");
      }
      // Every page showing it learns it was decided.
      send({ type: "unheld", session: kept.session, message: message.message });
      log(message.type, { session: kept.session, message: message.message });
      reply(message.rid, { ok: true, queued: release });
    },
    /** Ends what waited here past its time. */
    expire() {
      for (const [id, kept] of held) {
        if (now() - kept.since <= heldMs) continue;
        held.delete(id);
        send({ type: "unheld", session: kept.session, message: id });
        end(kept.session, id, "aborted");
      }
    },
  };
}
