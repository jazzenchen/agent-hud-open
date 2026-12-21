// The last part of Agent HUD's plugin for DeepSeek Harness: what the app
// leaves for a session's turn in progress (prompts/<session>/<id>.json).
// A steer (mode steer) puts words into the turn: Harness's steer reaches the
// turn's next step. It is refused when no turn runs or the session waits on
// an approval or a question, and is never queued instead; the file then
// names the turn it went into (steeredInto). A stop (mode stop) ends the
// turn through the session controller's `cancel`, as Harness's own stop
// button does, and keeps the messages queued after it; the file then names
// the turn it stopped (stopped). Like agent-hud-inbox.mjs it is not a module
// of its own: everything it uses comes from its caller there.

function runningTurn(agent) {
  return agent?.status === "running" && Number.isInteger(agent?.phase?.turn)
    ? agent.phase.turn : undefined;
}

/** Steers the words a prompt file holds; `waiting` names a session's asks. */
function steerer({ service, write, now, quietly, roots, waiting }) {
  /** The app's reason for a steer with no turn to go into (NO_TURN_TO_STEER). */
  const NO_TURN = "No turn is in progress to steer";
  /**
   * Steers the words into the session's turn in progress, out of its queue
   * of messages: Harness's steer reaches the turn's next step. With no turn
   * in progress a steer would start one, so it is refused before Harness is
   * asked. One the turn may have missed, because the turn ended or another
   * began meanwhile, names no turn: the app reports it as uncertain.
   */
  const steer = (sessionId, file, prompt) => {
    const controller = service("sessionController");
    const takenAt = now();
    write(file, { takenAt });
    const became = (what) => quietly(() => write(file, { takenAt, ...what }));
    // A host with no controller (`dsh headless`) takes no words: say so at
    // once rather than let the sender wait out the steer's lifetime.
    if (typeof controller?.prompt !== "function")
      return became({ refused: "This DeepSeek Harness host takes no messages" });
    const agent = roots().find((candidate) => candidate.id === sessionId);
    if (waiting?.(sessionId))
      return became({ refused: "The session waits on an approval or a question; a steer would not be read until it is answered" });
    const turn = runningTurn(agent);
    if (turn === undefined) return became({ refused: NO_TURN });
    if (prompt.turn && prompt.turn !== String(turn))
      return became({ refused: "The DeepSeek turn has changed" });
    // Re-read the live root in the submission microtask. A controller may
    // replace the agent object, even for the same session.
    const current = () => runningTurn(roots().find((candidate) => candidate.id === sessionId));
    return Promise.resolve()
      .then(() => {
        if (current() !== turn || now() >= prompt.expiresAt || waiting?.(sessionId))
          throw new Error("The DeepSeek steer is stale");
        return controller.prompt(
          {
            requestId: String(prompt.id),
            sessionId,
            mode: "steer",
            content: [{ type: "text", text: prompt.text }],
          },
          new AbortController().signal,
        );
      })
      .then(
        (result) => {
          if (result?.accepted === false)
            return became({ refused: String(result?.reason ?? "refused") });
          const still = current() === turn;
          became(still ? { startedAt: now(), steeredInto: String(turn) } : { startedAt: now() });
        },
        (error) => became({ refused: String(error?.message ?? error) }),
      );
  };
  /**
   * Stops the session's turn in progress, a waiting one included: Harness's
   * `cancel` ends it as the user's own stop does, and keeps the messages
   * queued after it. With no turn running nothing is asked of Harness. A
   * stop that names a turn (the one the app saw) ends only that one: it is
   * refused when another turn runs, so a stop never ends a turn its sender
   * did not see. A waiting turn, whose number Harness does not show, is
   * stopped whatever the stop names.
   */
  const stop = (sessionId, file, prompt) => {
    const controller = service("sessionController");
    const takenAt = now();
    write(file, { takenAt });
    const became = (what) => quietly(() => write(file, { takenAt, ...what }));
    if (typeof controller?.cancel !== "function")
      return became({ refused: "This DeepSeek Harness host cannot stop a turn" });
    const agent = roots().find((candidate) => candidate.id === sessionId);
    const turn = runningTurn(agent);
    if (turn === undefined && !waiting?.(sessionId))
      return became({ refused: NO_TURN_TO_STOP });
    const named = typeof prompt?.turn === "string" && prompt.turn !== "" ? prompt.turn : undefined;
    if (named !== undefined && turn !== undefined && String(turn) !== named)
      return became({ refused: `Turn ${named} has ended; turn ${turn} is in progress now and was not stopped` });
    return Promise.resolve()
      .then(() => controller.cancel({ sessionId }))
      .then(
        (result) =>
          became(
            result?.accepted === false
              ? { refused: String(result?.reason ?? "refused") }
              : { stoppedAt: now(), ...(turn === undefined ? {} : { stopped: String(turn) }) },
          ),
        (error) => became({ refused: String(error?.message ?? error) }),
      );
  };
  return { steer, stop };
}
/** The app's reason for a stop with no turn to end (NO_TURN_TO_STOP). */
const NO_TURN_TO_STOP = "No turn is in progress to stop";
