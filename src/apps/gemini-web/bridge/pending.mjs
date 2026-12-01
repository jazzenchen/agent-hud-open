// The messages the active bridge took from the mailbox and has not seen begin a turn, kept on disk by id alone, never
// their words. An entry is written before the mailbox marks the message taken, and removed only once its turn began
// or its end was recorded: a bridge that ends at any point (it crashed, Chrome closed) leaves what it owed here, and
// the next active bridge settles each entry (`bridge.mjs`), so Agent HUD never waits for an answer no page will give.
// Nothing taken is ever put to Gemini again: a message may have reached the page before the bridge ended.
import * as fs from "node:fs";

export function pending(file) {
  // message id -> { session, kind: "taken" | "handed" | "held", since }: since, for a handed one, when it was handed
  let entries = new Map();
  const save = () => {
    try {
      const temporary = file + "." + process.pid + ".tmp";
      fs.writeFileSync(temporary, JSON.stringify([...entries]), {
        mode: 0o600,
      });
      fs.renameSync(temporary, file);
    } catch {
      /* A bridge ending now leaves the message to Agent HUD's expiry. */
    }
  };
  return {
    /** What is owed now, read from disk: what bridges before this one left, and this one's own. */
    load() {
      try {
        entries = new Map(JSON.parse(fs.readFileSync(file, "utf8")));
      } catch {
        entries = new Map();
      }
      return [...entries]
        .map(([id, entry]) => ({ id, ...entry }))
        .filter(
          (entry) =>
            typeof entry.id === "string" && typeof entry.session === "string",
        );
    },
    /** Writes the entry, and throws when it could not: a message nobody owes must not be marked taken. */
    add(id, session, kind, since) {
      entries.set(
        id,
        since === undefined ? { session, kind } : { session, kind, since },
      );
      const temporary = file + "." + process.pid + ".tmp";
      fs.writeFileSync(temporary, JSON.stringify([...entries]), {
        mode: 0o600,
      });
      fs.renameSync(temporary, file);
    },
    remove(id) {
      if (entries.delete(id)) save();
    },
    /** Whether `id` is owed still: settled entries are not. */
    has: (id) => entries.has(id),
  };
}
