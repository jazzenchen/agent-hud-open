// Agent HUD's Gemini Web bridge (started by main.mjs). It keeps Agent HUD's mailbox for the Gemini conversations open
// in the browser, hands their messages to the pages (`handing.mjs`), records their turns where Agent HUD reads them
// (`turns.mjs`, `outbox.mjs`), holds another agent's words that look secret until the person decides (`holding.mjs`),
// and makes the calls Gemini asks for once the person confirmed them in the page (`calls.mjs`). Only the active bridge
// (`owner.mjs`) of the Chrome profile served (`profile.mjs`) does any of it, and it alone writes: one another profile
// starts stands by. Becoming the active one, it settles what the bridges before it owed (`recover.mjs`).
import { homedir } from "node:os";
import { caller } from "./calls.mjs";
import { HANDED_MS, handing } from "./handing.mjs";
import { holding } from "./holding.mjs";
import { valid } from "./mailbox.mjs";
import { sends } from "./native.mjs";
import { outbox } from "./outbox.mjs";
import { record } from "./records.mjs";
import { recovery } from "./recover.mjs";
import { scan } from "./redact.mjs";
import { requester } from "./requests.mjs";
import { turnBook } from "./turns.mjs";

export const VERSION = "0.1.0";
/** How often the bridge says which conversations it holds: Agent HUD trusts that word for 75 s. */
const PRESENT_MS = 20_000;
/** How often it looks for a message waiting for an idle conversation. */
const LOOK_MS = 2_000;
/** A held message nobody decided on ends as stopped. */
const HELD_MS = 60 * 60_000;
/** What a page says of a turn, or of a message it could not put in: the worker says it only once. While the records
 * cannot be read it waits for the claim that reads them, at most LATER words, as many as the worker keeps itself. */
const ONCE = ["turn", "failed"];
const LATER = 200;
const ENDED = "The Gemini Web bridge ended before it put the message to Gemini";
const BROKEN =
  "The note of which Chrome profile Gemini Web serves is broken: quit Chrome and run install.mjs --reset-profile";
const ALWAYS = { holds: () => true, release() {} };
const ANY = { served: (profile) => profile };
const FORGET = { load: () => [], add() {}, remove() {}, has: () => false };

const text = (value, max) =>
  typeof value === "string" && value.trim()
    ? value.trim().slice(0, max)
    : undefined;

export function bridge({
  port,
  box,
  records,
  relay,
  owner = ALWAYS,
  served = ANY,
  profile,
  taken = FORGET,
  channel = true,
  home = homedir(),
  log = () => {},
  now = Date.now,
  every = setInterval,
}) {
  const open = new Map(); // conversation -> { title, model, ready }
  const named = (session) => ({
    title: open.get(session)?.title,
    model: open.get(session)?.model,
  });
  const settled = (id) => taken.remove(id);
  // What a taken message became; the entry its take wrote stands if this cannot be written.
  const became = (id, session, kind) => {
    try {
      taken.add(id, session, kind);
    } catch {
      log("owed-unwritten", { session, message: id });
    }
  };
  const out = outbox({ records, now, log, earlier: records.recent?.() });
  const send = sends(port, log);
  // An answer too large for the browser still settles its request.
  const reply = (rid, body) =>
    send({ type: "result", rid, ...body }) ||
    send({ type: "result", rid, ok: false, error: "The answer is too large" });
  const keep = holding({ send, end, became, reply, log, now, heldMs: HELD_MS });
  const hands = handing({ taken, send, end, keep, log, now });
  const { handed } = hands;
  const book = turnBook({ out, named, now, handed, settled });
  const reqs = requester({ box, send, log, now });
  const owed = recovery({
    box,
    taken,
    adopt: hands.adopt,
    end,
    now,
    handedMs: HANDED_MS,
    reason: ENDED,
  });
  let active = false;
  let retrying = false; // the last rescan failed, even if its log could not be written
  let lastLogged = "";
  const later = []; // what the pages said while they could not be read, oldest first

  /** A message taken from the mailbox that Gemini never answered: its turn ends, so Agent HUD stops waiting, and
   * only once that is on disk is it no longer owed. */
  function end(session, delivered, stopReason) {
    const at = now();
    const value = record({
      session,
      turn: "message-" + delivered,
      state: "ended",
      startedAtMs: at,
      observedAtMs: at,
      delivered,
      stopReason,
      ...named(session),
    });
    out.put(session, value, () => settled(delivered));
  }

  /** Whether this bridge is the active one: its profile is the one served, and it holds the lock. Once active it
   * stays so until it ends: the profile served changes only while no bridge runs (`install.mjs --reset-profile`), so
   * no two profiles ever hand over while either has a message on its way. Becoming active, it settles what the
   * bridges before it owed. */
  function claim() {
    if (active) return true;
    // The note is read, and made the first time, only while holding the lock, as a reset forgets it only while
    // holding it: the profile this bridge read is the one it serves.
    if (!profile || !owner.holds()) return false;
    if (served.served(profile) !== profile) {
      owner.release();
      return false;
    }
    // What the bridge before this one wrote while this one stood by stands its time here too: read again under the
    // lock, before anything owed is settled or any word that waited is taken up. A bridge that cannot read it does
    // not become the active one: it lets the lock go and reads again at its next claim, so none of it is skipped.
    let earlier;
    try {
      earlier = records.rescan?.();
    } catch (error) {
      retrying = true;
      owner.release();
      const why = String(error?.message ?? error);
      const failure = JSON.stringify([error?.code, why]);
      if (
        failure !== lastLogged &&
        log("rescan-failed", { code: error?.code, error: why })
      )
        lastLogged = failure;
      return false;
    }
    retrying = false;
    lastLogged = "";
    active = true;
    out.stand(earlier);
    owed.start();
    // What the pages said meanwhile is taken up in order, after what is owed: a message they spoke of is not ended
    // first as unanswered, however long ago it was handed, as their words settle it.
    const words = later.splice(0);
    owed.run(
      new Set(
        words.map(
          (word) => word.session + ":" + (word.delivered ?? word.message),
        ),
      ),
    );
    for (const word of words) take(word);
    send({ type: "standby", standby: false });
    return true;
  }

  /** A word said once reaches a bridge not active yet: it joins the line the claim takes up, so the one that finds
   * the records readable goes after those before it. Only a bridge standing by because it cannot read them keeps the
   * line: one of a profile not served records no turn. */
  function wait(word) {
    later.push(word);
    if (!claim() && !retrying) later.pop();
    else if (later.length > LATER)
      log("word-dropped", { type: later.shift().type });
  }

  /** Takes up a word that waited; one that fails holds back none after it. */
  function take(word) {
    try {
      handlers[word.type](word);
    } catch (error) {
      log("error", { type: word.type, error: String(error?.message ?? error) });
    }
  }

  function present() {
    box.present(claim() ? [...open.keys()] : []);
  }

  function look() {
    if (!claim()) return;
    // What waits to be written, the turns no page watches any more, and what waited past its time.
    out.flush();
    book.reap();
    hands.expire();
    keep.expire();
    owed.run();
    reqs.poll();
    const waiting = new Set(box.boxes());
    for (const [session, state] of open) {
      // Nothing goes while its conversation cannot take it, a message is on its way to it, a turn of it runs, or the
      // record settling its last message still stands alone for Agent HUD to read.
      if (
        !state.ready ||
        handed.has(session) ||
        book.has(session) ||
        out.busy(session)
      )
        continue;
      // A message cleared to go goes first, now that its conversation can take it.
      const cleared = keep.next(session);
      if (cleared) {
        hands.hand(session, cleared);
        continue;
      }
      if (!waiting.has(session) || keep.has(session)) continue;
      const message = box.take(session, (id) =>
        taken.add(id, session, "taken"),
      );
      if (!message) continue;
      const findings = scan(message.text);
      if (findings.length) {
        keep.hold(session, message, findings);
        continue;
      }
      log("deliver", { session, message: message.id });
      hands.hand(session, message);
    }
  }

  /** The conversations open in the browser now, and whether each could take a message this moment. */
  function state(message) {
    const before = [...open.keys()].join(",");
    open.clear();
    for (const session of Array.isArray(message.sessions)
      ? message.sessions
      : []) {
      if (!valid(session?.id)) continue;
      open.set(session.id, {
        title: text(session.title, 200),
        model: text(session.model, 100),
        ready: session.ready === true,
      });
    }
    if ([...open.keys()].join(",") !== before) present();
  }

  async function hello(message) {
    // It says it is there at once, serving or not, before the relay starts: no profile is forgotten while it runs
    // (`install.mjs --reset-profile`).
    present();
    let tools = [];
    let error;
    try {
      tools = await relay.tools();
    } catch (reason) {
      error = reason.message;
    }
    const standby = !claim();
    // A broken note of which profile is served stands until a reset: the page says so.
    if (standby && served.broken?.()) error = BROKEN;
    const status = { ok: true, version: VERSION, channel: Boolean(channel) };
    reply(message.rid, { ...status, standby, tools, error });
  }

  const handlers = {
    hello,
    state,
    replay: keep.replay,
    // Only the active bridge records turns: one of a profile not served would replace what the active one wrote.
    turn(message) {
      if (!active) return;
      const delivered = book.turn(message);
      if (delivered) owed.observed(message.session, delivered);
    },
    call: caller({ box, relay, claim, home, reply, log }),
    release: keep.decide,
    discard: keep.decide,
    failed(message) {
      const { session, message: id } = message;
      if (!active || !valid(session) || !valid(id)) return;
      if (handed.get(session)?.id === id) hands.failed(message);
      else owed.observed(session, id, () => end(session, id, "error"));
    },
    unrouted: hands.unrouted,
    "request-result": reqs.done,
  };
  port.on("message", (message) => {
    const handler = Object.hasOwn(handlers, message?.type)
      ? handlers[message.type]
      : undefined;
    if (!handler) return;
    // The worker's hello says which Chrome profile this bridge is in.
    if (message.type === "hello" && valid(message.profile))
      profile ??= message.profile;
    // Every word is taken up by a bridge that knows whether it is the active one and has taken over what the ones
    // before it owed: a turn the worker kept for it may come before its first look.
    Promise.resolve()
      .then(() => {
        if (!active && ONCE.includes(message.type)) return wait(message);
        claim();
        return handler(message);
      })
      .catch((error) =>
        log("error", {
          type: message.type,
          error: String(error?.message ?? error),
        }),
      );
  });

  // A timer's error is logged, never thrown out of the timer, where it would end the bridge.
  const safely = (fn) => () => {
    try {
      fn();
    } catch (error) {
      log("error", { type: fn.name, error: String(error?.message ?? error) });
    }
  };
  const timers = [
    every(safely(present), PRESENT_MS),
    every(safely(look), LOOK_MS),
  ];
  return {
    look,
    present,
    stop() {
      for (const timer of timers) clearInterval(timer);
      out.flush();
      box.absent();
      relay.close();
      owner.release();
    },
  };
}
