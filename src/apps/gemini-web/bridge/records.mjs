// The turn records Agent HUD reads for Gemini Web (`agents::parse_observation`): one file per turn in the bridge's
// `turns/` folder, named by the hash of the session and turn, of at most 64 KiB. Only each conversation's latest turn
// is kept: Agent HUD holds only the newest anyway, and a removed record of an older turn changes nothing there.
import * as fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";

export const SOURCE = "gemini-web";
/** The reply's words Agent HUD keeps of a turn, as a hook's. */
export const MESSAGE_CHARS = 40_000;
/** The most of a turn's prompt Agent HUD keeps, as a hook's. */
const PROMPT_BYTES = 8 * 1024;
/** The prompt of a turn the person began: Agent HUD reads only that it is none of its messages. */
export const OWN_WORDS = "(the person's own words in Gemini)";
/** Under Agent HUD's 64 KiB limit for a record, with room for the rest of it. */
const RECORD_BYTES = 60 * 1024;
const WEEK = 7 * 86_400_000;

const sha256 = (text) => createHash("sha256").update(text).digest("hex");

/** `text` cut to at most `bytes` of UTF-8, never in the middle of a character. */
export function bounded(text, bytes) {
  let out = "";
  let size = 0;
  for (const character of text) {
    size += Buffer.byteLength(character);
    if (size > bytes) break;
    out += character;
  }
  return out;
}

/** The record of one turn of conversation `session`. */
export function record({
  session,
  turn,
  state,
  startedAtMs,
  observedAtMs,
  title,
  model,
  delivered,
  prompt,
  message,
  stopReason,
}) {
  return {
    version: 1,
    sessionID: SOURCE + ":" + session,
    title: title || "Gemini",
    workspace: null,
    model: model || "Gemini",
    providerID: "google",
    turnID: turn,
    state,
    startedAtMs,
    observedAtMs: Math.max(observedAtMs ?? Date.now(), startedAtMs),
    stopReason,
    delivered,
    prompt:
      typeof prompt === "string" ? bounded(prompt, PROMPT_BYTES) : undefined,
    message,
  };
}

/** `value` with its message cut to what Agent HUD keeps, so the record fits. */
export function fitted(value) {
  if (typeof value.message !== "string") return value;
  let characters = Array.from(value.message).slice(0, MESSAGE_CHARS);
  let out = { ...value, message: characters.join("") };
  while (
    Buffer.byteLength(JSON.stringify(out)) > RECORD_BYTES &&
    characters.length > 0
  ) {
    characters = characters.slice(0, Math.floor(characters.length * 0.8));
    out = { ...value, message: characters.join("") };
  }
  return out;
}

export function turnRecords(folder, now = Date.now) {
  const latest = new Map();
  fs.mkdirSync(folder, { recursive: true, mode: 0o700 });
  const write = (file, value) => {
    const temporary = file + "." + process.pid + ".tmp";
    fs.writeFileSync(temporary, JSON.stringify(value), { mode: 0o600 });
    fs.renameSync(temporary, file);
  };
  const remove = (file) => {
    try {
      fs.unlinkSync(file);
    } catch {
      /* Already gone. */
    }
  };
  let kept = new Map(); // sessionID -> the newest record found of it
  /** What is in the folder, as this bridge starts and again as it takes over (another may have written meanwhile):
   * each conversation's newest turn stays, older turns, stale records and what is no record go. A file that cannot be
   * read now may hold the reply that settled a message: it stays, and with `strict` the disk's error is thrown. */
  function scan(strict) {
    const found = [];
    for (const name of fs.readdirSync(folder)) {
      if (!name.endsWith(".json")) continue;
      const file = join(folder, name);
      let stat;
      let text;
      try {
        stat = fs.statSync(file);
        text = fs.readFileSync(file, "utf8");
      } catch (error) {
        // One gone meanwhile, or a folder, is no record to read again.
        if (strict && !["ENOENT", "EISDIR"].includes(error?.code)) throw error;
        continue;
      }
      try {
        const value = JSON.parse(text);
        if (now() - stat.mtimeMs > WEEK || typeof value.sessionID !== "string")
          remove(file);
        else
          found.push({
            file,
            session: value.sessionID,
            at: Number(value.observedAtMs) || 0,
            value,
            written: stat.mtimeMs,
          });
      } catch {
        remove(file);
      }
    }
    found.sort((a, b) => a.at - b.at);
    latest.clear();
    kept = new Map();
    for (const entry of found) {
      const previous = latest.get(entry.session);
      if (previous) remove(previous);
      latest.set(entry.session, entry.file);
      kept.set(entry.session, entry);
    }
  }
  scan();
  /** The newest record of each conversation found, and when it was written. */
  const recent = () =>
    [...kept.values()]
      .filter(({ session }) => session.startsWith(SOURCE + ":"))
      .map(({ session, value, written }) => ({
        session: session.slice(SOURCE.length + 1),
        value,
        written,
      }));
  return {
    /** Writes the turn's record; the conversation's earlier turn record goes. */
    put(value) {
      const out = fitted(value);
      const file = join(
        folder,
        sha256(out.sessionID + "\0" + out.turnID) + ".json",
      );
      write(file, out);
      const previous = latest.get(out.sessionID);
      if (previous && previous !== file) remove(previous);
      latest.set(out.sessionID, file);
      return file;
    },
    /** The newest record of each conversation that earlier runs left, and when it was written. */
    recent,
    /** The same, read from the folder again: a bridge that stood by takes over what the one before wrote since.
     * Throws when any of it cannot be read now. */
    rescan() {
      scan(true);
      return recent();
    },
  };
}
