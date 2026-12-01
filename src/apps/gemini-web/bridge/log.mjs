// The bridge's log: what happened and when, never anyone's words. Its standard output belongs to the browser, so
// nothing is printed; the log keeps about a megabyte, then starts again beside its last copy.
import { appendFileSync, mkdirSync, renameSync, statSync } from "node:fs";
import { dirname } from "node:path";

const LIMIT = 1024 * 1024;

export function logger(path) {
  if (!path) return () => false;
  try {
    mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  } catch {
    /* Logging then does nothing. */
  }
  return (event, fields = {}) => {
    try {
      if (statSync(path, { throwIfNoEntry: false })?.size > LIMIT)
        renameSync(path, path + ".1");
      appendFileSync(
        path,
        JSON.stringify({ at: new Date().toISOString(), event, ...fields }) +
          "\n",
        { mode: 0o600 },
      );
      return true;
    } catch {
      /* A log that cannot be written never stops the bridge. */
      return false;
    }
  };
}
