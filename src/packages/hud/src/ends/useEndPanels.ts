import type { Session } from "@agent-hud/protocol";
import { useHeldArrivals } from "../held/useHeldArrivals";
import { useHeldEnd } from "../held/useHeldEnd";
import { useClipEnd, type useInspectView } from "../inspect/useClipEnd";
import type { HUDConfig } from "../model";
import type { HUDFlightCommand } from "../scene/flight-queue";
import type { EndSide } from "./end-geometry";

/** The dock's ends with a panel of their own: the clipboard's, and the
 * messages not delivered, each counted once its plane landed. `view` is the
 * one whose panel shows, `counts` how many each shows, and `flight` what the
 * layer that flies the planes takes. */
export function useEndPanels(
  config: HUDConfig,
  hovered: EndSide | null,
  open: boolean,
  inspected: ReturnType<typeof useInspectView>,
  {
    flights,
    sessions,
  }: {
    flights?: readonly HUDFlightCommand[];
    sessions: readonly Session[];
  },
) {
  const clip = useClipEnd(config, hovered, open, inspected);
  const { arriving, land } = useHeldArrivals(flights, config.hidesFlights);
  const held = useHeldEnd(hovered, open, arriving, sessions);
  const view: EndSide | null = clip.viewing
    ? "clip"
    : held.viewing
      ? "held"
      : null;
  return {
    clip,
    held,
    flight: {
      flights: config.hidesFlights ? undefined : flights,
      onHeld: land,
    },
    view,
    counts: { held: held.messages.length, clip: clip.shown ? 1 : 0 },
  };
}

export type EndPanels = ReturnType<typeof useEndPanels>;
