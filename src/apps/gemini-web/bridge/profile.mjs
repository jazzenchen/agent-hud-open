// Which Chrome profile the bridge serves. Each profile runs the extension with a worker and a bridge of its own, and
// one bridge at a time is active (`owner.mjs`), so one profile is the one served: the first to say hello. A bridge of
// any other profile stands by: it takes no message, takes over nothing and records no turn, so a message one profile
// handed is only ever settled in that profile. The note changes only while no bridge runs (`install.mjs
// --reset-profile`): a bridge once active serves its profile until it ends.
import * as fs from "node:fs";

export function profiles(file) {
  /** What the note says: `{ profile }`, `{ absent }`, `{ broken }` (it says nothing whole), or `{ unknown }` when the
   * disk could not say now. */
  const read = () => {
    let text;
    try {
      text = fs.readFileSync(file, "utf8");
    } catch (error) {
      return error?.code === "ENOENT" ? { absent: true } : { unknown: true };
    }
    try {
      const { profile } = JSON.parse(text);
      if (typeof profile === "string" && profile) return { profile };
    } catch {
      /* Broken: it says no profile. */
    }
    return { broken: true };
  };
  return {
    /** The profile served now; `profile` becomes it when there is no note yet. Undefined when the note cannot be
     * read now or says nothing whole: such a note stands until a reset, as two bridges repairing it at once could each
     * take its own profile for the one served. */
    served(profile) {
      const now = read();
      if (!now.absent) return now.profile;
      // The note appears whole or not at all: written aside, then linked in place (the first link wins).
      const aside = file + "." + process.pid + ".tmp";
      try {
        fs.writeFileSync(aside, JSON.stringify({ profile }), { mode: 0o600 });
        fs.linkSync(aside, file);
      } catch {
        /* Another bridge wrote it first, or it could not be written: what the note says now holds. */
      } finally {
        try {
          fs.unlinkSync(aside);
        } catch {
          /* Never written. */
        }
      }
      return read().profile;
    },
    /** Whether the note says nothing whole: only `install.mjs --reset-profile` puts that right. */
    broken: () => Boolean(read().broken),
  };
}
