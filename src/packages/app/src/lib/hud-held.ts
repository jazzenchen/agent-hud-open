import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { HeldView } from "@agent-hud/protocol";
import type { HeldServices } from "@agent-hud/hud/PanelContext";

/** One request to the host's message bubble (`held_request`). */
const ask = (method: string, params: Record<string, unknown> = {}) =>
  invoke<HeldView>("held_request", { method, params });

/** The messages that wait for the person, as every HUD window hears them
 * (`hud:held`), and what the person does with one. */
export const hudHeld: HeldServices | undefined = isTauri()
  ? {
      state: () => ask("state"),
      subscribe: (listener) => {
        const subscription = listen<HeldView>("hud:held", ({ payload }) =>
          listener(payload),
        );
        return () => void subscription.then((unlisten) => unlisten());
      },
      act: (id, action) => ask("act", { id, action }),
    }
  : undefined;
