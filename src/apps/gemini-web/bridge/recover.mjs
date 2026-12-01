// What the bridges before this one owed (`pending.mjs`), settled once this bridge became the active one. An entry goes
// only once its end is on disk (`outbox.mjs`) or the mailbox says nothing was put to Gemini; one the disk could not
// tell about stays for the next look, unless what is owed settled it meanwhile (its turn began). A message whose file
// is gone was taken: Agent HUD sweeps a taken message's file a minute after it was taken. A message handed to a page
// whose deadline may not have passed is not ended at once: a page that had it may still put it to Gemini until then,
// and say so to this bridge, so it waits as handed and ends as failed only once no page can put it in (`bridge.mjs`).
// One a page already spoke of while this bridge stood by waits so however long ago it was handed: that word settles it.
import { valid } from "./mailbox.mjs";

export function recovery({ box, taken, adopt, end, now, handedMs, reason }) {
  let left = [];
  return {
    /** This bridge became the active one: what is owed is what the ones before it left. */
    start() {
      left = taken.load();
    },
    /** `spoken`: the session and message pairs whose page reports are about to be taken up. */
    run(spoken) {
      left = left.filter((entry) => {
        if (!taken.has(entry.id)) return false;
        if (!valid(entry.session) || !valid(entry.id)) {
          taken.remove(entry.id);
          return false;
        }
        const sealed = box.seal(entry.session, entry.id, reason);
        if (sealed === "retry") return true;
        if (sealed === "refused" || sealed === "closed") {
          taken.remove(entry.id);
          return false;
        }
        const reported =
          entry.kind === "handed" &&
          spoken?.has(entry.session + ":" + entry.id);
        const pageMayHaveIt =
          entry.kind === "handed" &&
          typeof entry.since === "number" &&
          (reported || now() - entry.since <= handedMs);
        if (pageMayHaveIt && adopt(entry)) return false;
        if (reported) return true;
        end(
          entry.session,
          entry.id,
          entry.kind === "held" ? "aborted" : "error",
        );
        return false;
      });
    },
    /** A page report takes over from recovery even if seal still needs a retry.
     * Its record owns settlement now; the disk ledger stays until that record is written. */
    observed(session, id, finish) {
      const index = left.findIndex(
        (entry) =>
          entry.kind === "handed" &&
          entry.session === session &&
          entry.id === id,
      );
      if (index < 0) return;
      finish?.();
      left.splice(index, 1);
    },
  };
}
