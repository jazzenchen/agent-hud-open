// The calls Gemini asks of Agent HUD, made one at a time with the calling conversation noted first (`calls/<pid>/`):
// the only note standing when Agent HUD names a sender is then the call it is naming. A note that could not be
// removed stops every later call until it goes, so an old note never stands beside a new one with the same words.
// Agent HUD names a call's sender when it takes the call up: a call it never answered takes the relay with it, and no
// call is noted until Agent HUD answers again, so a late take of that call finds no other call's note.
import { randomUUID } from "node:crypto";
import { action } from "./actions.mjs";
import { valid } from "./mailbox.mjs";

export function caller({ box, relay, claim, home, reply, log }) {
  let queue = Promise.resolve();
  const stuck = new Set(); // notes of earlier calls that could not be removed
  let unsure = false; // a call went unanswered: Agent HUD may take it up still

  async function make(message) {
    const { rid, session } = message;
    let parsed;
    try {
      parsed = action(message.action);
    } catch (error) {
      return reply(rid, { ok: false, error: error.message });
    }
    if (!valid(session))
      return reply(rid, {
        ok: false,
        error: "This conversation has no id yet: send it a first message",
      });
    if (parsed.writes && message.confirmed !== true)
      return reply(rid, { ok: false, error: "Not confirmed in the page" });
    if (!claim())
      return reply(rid, {
        ok: false,
        error: "Gemini Web is active in another Chrome profile",
      });
    for (const id of stuck) if (box.called(id)) stuck.delete(id);
    if (stuck.size)
      return reply(rid, {
        ok: false,
        error:
          "An earlier call's note could not be removed; nothing goes until it is",
      });
    if (unsure) {
      try {
        await relay.tools(); // a fresh relay, answered: Agent HUD is past the call it never answered
        unsure = false;
      } catch (error) {
        return reply(rid, {
          ok: false,
          error:
            "Agent HUD has not answered since a call went unanswered: " +
            error.message,
        });
      }
    }
    const id = randomUUID();
    if (!box.calling(session, parsed.tool, parsed.args, id))
      return reply(rid, {
        ok: false,
        error: "The calling conversation could not be noted for Agent HUD",
      });
    log("call", { session, tool: parsed.tool });
    try {
      const result = await relay.call(parsed.tool, parsed.args);
      reply(rid, {
        ok: !result.error,
        result: result.value,
        text: result.text,
        ignored: parsed.ignored,
      });
    } catch (error) {
      if (error?.code === "ETIMEDOUT") {
        unsure = true;
        relay.close();
      }
      reply(rid, { ok: false, error: error.message, uncertain: parsed.writes });
    } finally {
      if (!box.called(id)) stuck.add(id);
    }
  }

  /** Makes the call once those before it are done. */
  return (message) => {
    const run = queue.then(() => make(message));
    queue = run.catch(() => {});
    return run;
  };
}
