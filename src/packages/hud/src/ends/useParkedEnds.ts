import { useCallback, useEffect, useState } from "react";
import type { Approval, IslandEvent, Session } from "@agent-hud/protocol";
import type { EndSide } from "./end-geometry";
import {
  dropMessages,
  emptyEnds,
  fadeOldest,
  keepUnseen,
  keepWaiting,
  parkCard,
  TAIL_FADE_MS,
  type ParkedCard,
} from "./end-queue";
import type { EndsLink } from "./ends-link";
import { useEndFade } from "./useEndFade";
import { useEndsSharing } from "./useEndsSharing";

export type { EndFade } from "./useEndFade";

/** The requests and messages parked at the dock's ends, which of them a
 * hovered end shows, and what the person can do with them there. With a
 * `link`, every screen's HUD keeps the same ends: what is parked, let go or
 * held open on one screen is so on all of them. */
export function useParkedEnds({
  requests,
  hovered,
  link,
  fadeMs,
  leavesOut,
  sessions,
}: {
  requests: Approval[];
  /** The end whose panel is open. */
  hovered: EndSide | null;
  link?: EndsLink;
  /** How often the tail lets its oldest message go; 0, never. */
  fadeMs?: number;
  /** Messages this screen does not show, though it holds them for the
   * screens that do. */
  leavesOut?: (event: IslandEvent) => boolean;
  /** The snapshot's sessions: a reply whose session the person opened in
   * its own app, or that began a newer turn, leaves the tail. */
  sessions?: readonly Session[];
}) {
  const [parked, setParked] = useState(emptyEnds);
  const [picked, setPicked] = useState<string | null>(null);
  const waitingIds = requests.map((request) => request.id);
  useEffect(
    () => setParked((ends) => keepWaiting(ends, waitingIds)),
    [waitingIds.join("\0")],
  );
  // Every screen reads the same sessions, so each lets the same replies go.
  useEffect(() => {
    if (sessions) setParked((ends) => keepUnseen(ends, sessions));
  }, [sessions, parked.tail]);
  const tail = leavesOut
    ? parked.tail.filter((item) => !leavesOut(item.event))
    : parked.tail;
  const head = parked.head
    .map((id) => requests.find((request) => request.id === id))
    .filter((request): request is Approval => Boolean(request));
  const view: EndSide | null =
    hovered === "head" && head.length
      ? "head"
      : hovered === "tail" && tail.length
        ? "tail"
        : null;
  useEffect(() => setPicked(null), [view]);
  const { share, claimed, heldElsewhere } = useEndsSharing(
    link,
    parked,
    setParked,
    view === "tail",
  );
  // Each screen lets its own oldest go; holding the same messages, and
  // stopping together, they let the same ones go.
  const fade = useEndFade({
    active: parked.tail.length > 0,
    paused: view === "tail" || heldElsewhere,
    ms: fadeMs ?? TAIL_FADE_MS,
    done: () => setParked(fadeOldest),
    repeat: true,
  });
  const request =
    view === "head"
      ? (head.find((r) => r.id === picked) ?? head[0])
      : undefined;
  const message =
    view === "tail"
      ? (tail.find((item) => item.id === picked) ?? tail[0])
      : undefined;
  const park = useCallback(
    (card: ParkedCard) => {
      setParked((ends) => parkCard(ends, card));
      share({ type: "park", card });
    },
    [share],
  );
  const dropAll = useCallback(
    (ids: string[]) => {
      setParked((ends) => dropMessages(ends, ids));
      share({ type: "drop", ids });
    },
    [share],
  );
  const drop = useCallback((id: string) => dropAll([id]), [dropAll]);
  const clear = () => dropAll(tail.map((item) => item.id));
  /** This screen shows these cards and will park them. */
  const claim = useCallback(
    (ids: string[]) => {
      if (ids.length) share({ type: "claim", ids });
    },
    [share],
  );
  return {
    view,
    head,
    tail,
    request,
    message,
    fade,
    park,
    pick: setPicked,
    drop,
    clear,
    claim,
    claimed,
  };
}

export type ParkedEnds = ReturnType<typeof useParkedEnds>;
