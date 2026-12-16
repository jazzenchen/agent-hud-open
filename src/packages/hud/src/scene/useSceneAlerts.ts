import { useEffect, useMemo, useRef } from "react";
import type { Snapshot } from "@agent-hud/protocol";
import { glowAlert } from "../glow-alert";
import { useIslandNews } from "../IslandNews";
import { vendorKey, type HUDConfig, type HUDVendor } from "../model";
import type { EndSide } from "../ends/end-geometry";
import type { EndPanels } from "../ends/useEndPanels";
import type { ParkedCard } from "../ends/end-queue";

/** The island alert on show (a request or an event) and those queued behind
 * it, whether it sits inside the open usage panel, and the rim's flash for it.
 * An end whose panel is open (`endView`) shows what waits there instead;
 * `counts` is how many each end shows, leaving out cards still flying to it. */
export function useSceneAlerts({
  snapshot,
  config,
  vendors,
  held,
  silenced,
  underPointer,
  open,
  ends,
}: {
  snapshot: Snapshot;
  config: HUDConfig;
  vendors: HUDVendor[];
  /** The pointer or the keyboard is on the HUD: an event stays. */
  held: boolean;
  silenced: boolean;
  underPointer: boolean;
  open: boolean;
  ends: {
    /** The end the pointer is on. */
    hovered: EndSide | null;
    /** The ends with a panel of their own. */
    panels: Pick<EndPanels, "view" | "counts">;
    onPark: (card: ParkedCard, source: string) => void;
    arriving: ReadonlySet<string>;
  };
}) {
  // A screen that hides requests has none: it shows no card for one, claims
  // none, and keeps no head. One that hides messages is silent for them and
  // draws no tail, though it holds what the other screens park there.
  const allRequests = config.hidesRequests
    ? []
    : [...snapshot.approvals].sort(
        (a, b) => Date.parse(a.createdAt) - Date.parse(b.createdAt),
      );
  const usagePanelOpenRef = useRef(false);
  const allowsInlineUsageAlert = !(
    config.mode !== "notch" && config.separatesAgents
  );
  const news = useIslandNews(
    snapshot,
    held,
    allRequests,
    vendors.map((v) => v.key),
    silenced || config.hidesMessages,
    underPointer,
    open && allowsInlineUsageAlert,
    {
      hovered:
        open && !(config.hidesMessages && ends.hovered === "tail")
          ? ends.hovered
          : null,
      onPark: ends.onPark,
      fadeMs: config.messageFadeSeconds * 1000,
      hidesQuotaAlerts: config.hidesQuotaAlerts,
    },
  );
  const event = news.event;
  const request = news.request;
  const parked = news.ends;
  // The requests a card lists: the head's own when it is open, otherwise
  // those not parked there yet.
  const requests =
    parked.view === "head"
      ? parked.head
      : allRequests.filter((r) => !parked.head.some((h) => h.id === r.id));
  const counts: Record<EndSide, number> = {
    ...ends.panels.counts,
    head: parked.head.filter((r) => !ends.arriving.has(r.id)).length,
    tail: config.hidesMessages
      ? 0
      : parked.tail.filter((m) => !ends.arriving.has(m.id)).length,
  };
  // The rim flashes once for each card that comes out, over its sender's colours.
  const { request: freshRequest, event: freshEvent } = news.fresh;
  const glowFlash = useMemo(
    () =>
      glowAlert(
        freshRequest
          ? {
              id: freshRequest.id,
              kind: "request",
              vendor: vendorKey(freshRequest.source),
            }
          : freshEvent
            ? {
                id: freshEvent.id,
                kind: freshEvent.kind,
                vendor: vendorKey(freshEvent.source),
                outcome: freshEvent.outcome,
              }
            : null,
        vendors
          .filter((vendor) => vendor.used != null)
          .map((vendor) => vendor.key),
      ),
    [freshRequest?.id, freshEvent?.id, vendors],
  );
  useEffect(() => {
    if (open && !request && !event) {
      usagePanelOpenRef.current = true;
    } else if (!open) {
      usagePanelOpenRef.current = false;
    }
  }, [open, request, event]);
  const inUsagePanel = Boolean(
    open &&
    !parked.view &&
    !ends.panels.view &&
    !request &&
    event &&
    allowsInlineUsageAlert &&
    (news.inUsagePanel || usagePanelOpenRef.current),
  );
  return {
    requests,
    news,
    request,
    event,
    glowFlash,
    inUsagePanel,
    endView: ends.panels.view ?? parked.view,
    counts,
  };
}
