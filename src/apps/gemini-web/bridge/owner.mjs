// One bridge at a time takes Gemini Web's messages and makes its calls: the one holding an exclusive lock on the lock
// file, which the kernel keeps while the bridge's process runs (`flock`, taken by `open` with macOS's O_EXLOCK) and
// lets go of when the process ends, however it ends. There is no lock left behind to take over, so no two bridges are
// ever active at once: one another Chrome profile starts stands by, no two processes put messages to one
// conversation, and every note of a call under `calls/<pid>/` is the active bridge's own.
import * as fs from "node:fs";

/** macOS's `open` flag that takes an exclusive `flock` on the file it opens (Node names no constant for it). */
const O_EXLOCK = 0x20;

export function owner(file, platform = process.platform) {
  let fd = null;
  return {
    /** Whether this bridge is the active one: it holds the lock, or takes it now because no running bridge does. */
    holds() {
      if (fd !== null) return true;
      // Elsewhere there is no lock this bridge can rely on: it stands by.
      if (platform !== "darwin") return false;
      const flags =
        fs.constants.O_RDWR |
        fs.constants.O_CREAT |
        fs.constants.O_NONBLOCK |
        O_EXLOCK;
      try {
        fd = fs.openSync(file, flags, 0o600);
      } catch {
        return false; // A running bridge holds it (EAGAIN), or the file cannot be opened.
      }
      try {
        fs.ftruncateSync(fd, 0);
        fs.writeSync(fd, String(process.pid));
      } catch {
        /* The pid is only for people reading the file: the lock is what counts. */
      }
      return true;
    },
    release() {
      if (fd === null) return;
      try {
        fs.closeSync(fd);
      } catch {
        /* Closed already: the lock went with it. */
      }
      fd = null;
    },
  };
}
