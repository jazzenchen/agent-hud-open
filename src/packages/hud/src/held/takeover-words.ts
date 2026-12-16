// What the person is told about taking a held message's session over: where
// another program still has it, so they close it there first. Agent HUD
// never ends another program's process to take a session.
import type { Takeover } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";

/** Where to let go of the session, or why it can't be taken over; null when
 * the button alone says it (free to take) or there is nothing to say. */
export function takeoverHint(
  takeover: Takeover | null | undefined,
  t: Translate,
): string | null {
  if (!takeover || takeover.state === "ours") return null;
  // Held or free alike: closing the other program would not let Agent HUD
  // take it either.
  if (!takeover.takes) {
    return t("Agent HUD can't take Antigravity conversations over yet.");
  }
  if (takeover.state === "free") return null;
  switch (takeover.holder) {
    case "claudeTerminal":
      return t(
        "Claude Code has this session open in a terminal. Exit it there, then take it over.",
      );
    case "claudeDesktop":
      return t(
        "The Claude app has this session open. It lets go by itself after 5 idle minutes; then you can take it over.",
      );
    // It takes messages as it is: nothing to close.
    case "claudeBackground":
      return null;
    case "codexCli":
      return t(
        "Codex has this session open in a terminal. Exit codex there, then take it over.",
      );
    case "codexApp":
      return t(
        "The Codex app keeps this session until it goes unviewed for 3 hours, or until you quit the app. Then you can take it over.",
      );
    case "antigravityApp":
      return t(
        "Antigravity has this conversation open. Quit Antigravity, with no conversation running, then take it over.",
      );
  }
}
