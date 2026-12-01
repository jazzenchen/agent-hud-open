import { Send } from "lucide-react";
import { useT } from "@agent-hud/ui/format-context";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertInk, alertText } from "../tokens";
import { HeldRow } from "./HeldRow";
import type { HeldEnd } from "./useHeldEnd";

/** The bubble's panel: the messages between agents that were not delivered,
 * newest first, each for the person to send or cancel. Going to a session
 * moves the HUD aside (`handoff`). */
export function HeldPanel({
  held,
  light,
  handoff,
}: {
  held: HeldEnd;
  light: boolean;
  handoff: () => void;
}) {
  const t = useT();
  const ground = useGround(light);
  const { failed } = held;
  return (
    <div style={cardColumn(8)}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "0 4px",
          fontSize: 11,
          fontWeight: 600,
          color: alertInk(0.55, ground),
        }}
      >
        <Send size={12} strokeWidth={2} aria-hidden="true" />
        {t("Messages not delivered")}
        {held.messages.length > 0 && (
          <span
            style={{
              fontSize: 10,
              fontVariantNumeric: "tabular-nums",
              color: alertText("turn", ground),
              padding: "2px 6px",
              borderRadius: 999,
              background: "rgba(130, 170, 255, 0.16)",
            }}
          >
            {held.messages.length}
          </span>
        )}
      </div>
      {failed && !held.messages.some(({ id }) => id === failed.id) && (
        <div
          role="alert"
          style={{
            padding: "0 4px",
            fontSize: 11,
            lineHeight: 1.4,
            overflowWrap: "anywhere",
            color: alertText("warning", ground),
          }}
        >
          {failed.reason}
        </div>
      )}
      {held.messages.map((message) => (
        <HeldRow
          key={message.id}
          message={message}
          held={held}
          light={light}
          handoff={handoff}
        />
      ))}
    </div>
  );
}
