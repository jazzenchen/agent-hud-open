// Why a message waits for the person, in their words. The host sends a code
// (`held_view`); the reason its sender was told is for agents and logs and
// never comes to the screen.
import type { Translate } from "@agent-hud/ui/format";

/** Every code the host may send for a held message. One it adds later reads
 * as "It wasn't delivered." until this list words it. */
export const HELD_CODES = [
  "waiting",
  "cannotStart",
  "notTaken",
  "messagesOff",
  "clientClosed",
  "notStartedHere",
  "languageServerOff",
  "refused",
  "timedOut",
  "mayHaveRun",
  "cancelled",
  "macProblem",
  "closed",
  "unreachable",
  "passLimit",
  "hookFailed",
  "noTurn",
  "queued",
  "taken",
  "notSent",
  "notChosen",
  "archived",
] as const;

/** The words for `code`; `client` is the recipient's name as people know it. */
export function heldReason(
  code: string,
  client: string,
  t: Translate,
  waitingFor?: string | null,
): string {
  const named = { client };
  switch (code) {
    case "waiting": {
      const waiting = t(
        "Waiting for this session. Agent HUD will send the message once it is available.",
      );
      if (
        waitingFor === "languageServerOff" ||
        waitingFor === "notStartedHere"
      ) {
        return `${waiting} ${heldReason(waitingFor, client, t)}`;
      }
      return waiting;
    }
    case "cannotStart":
      return t(
        "A new session could not be started. The original message is still here.",
      );
    case "notTaken":
      return t(
        "{{client}} did not take it within an hour. It won't be sent automatically.",
        named,
      );
    case "messagesOff":
      return t(
        "Sending messages to {{client}} is turned off in Agent HUD.",
        named,
      );
    case "clientClosed":
      return t(
        "{{client}} isn't open, or doesn't have this session open.",
        named,
      );
    case "notStartedHere":
      return t(
        "Agent HUD didn't start this session, so it goes on only in {{client}}.",
        named,
      );
    case "languageServerOff":
      return t(
        "Interacting with Antigravity Desktop or IDE requires Language Server. Enable it in Settings → Agents → Antigravity.",
      );
    case "refused":
      return t("{{client}} turned it down.", named);
    case "timedOut":
      return t("{{client}} didn't answer in time.", named);
    case "mayHaveRun":
      return t(
        "It may have gone in, but nothing confirmed it. Look in the session; Agent HUD will not send it again.",
      );
    case "cancelled":
      return t("It was cancelled before it went in.");
    case "macProblem":
      return t("Agent HUD couldn't hand it over. Nothing went in.");
    case "closed":
      return t(
        "Agent HUD doesn't let agents send messages to {{client}} right now.",
        named,
      );
    case "unreachable":
      return t(
        "{{client}} can't take messages in this session right now.",
        named,
      );
    case "passLimit":
      return t(
        "It would pass messages on more times than agents may (Settings → Messages).",
      );
    case "hookFailed":
      return t(
        "{{client}}'s Agent HUD hook couldn't read it. It still waits in the session's queue.",
        named,
      );
    case "noTurn":
      return t("It was meant for a turn in progress, and none was running.");
    case "queued":
      return t(
        "It is in the session's queue and goes in when the session can take it.",
      );
    case "taken":
      return t(
        "The session had already taken this message, so it can't be cancelled.",
      );
    case "notChosen":
      return t(
        "The engine chosen for {{client}} in Settings → Messages can't take messages in this session.",
        named,
      );
    case "archived":
      return t("This session is archived, so the message can't be sent.");
    default:
      return t("It wasn't delivered.");
  }
}
