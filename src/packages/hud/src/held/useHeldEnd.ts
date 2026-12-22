import { useCallback, useEffect, useState } from "react";
import type { HeldAction, HeldView, Session } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import type { EndSide } from "../ends/end-geometry";
import { usePanelServices } from "../PanelContext";

const EMPTY: HeldView = { messages: [] };

/** How often an open panel asks again: what can be done with a message
 * changes as its session runs, idles or closes. */
const REFRESH_MS = 5000;
/** Past this age a message goes only once its age was said: what it says may
 * no longer hold. */
export const OLD_MS = 3_600_000;

/** The bubble of messages that wait for the person, and its panel's own
 * state, kept where both the panel and its measuring copy read it, so they
 * draw at the same height. A message a plane is still bringing (`arriving`)
 * is not there yet. */
export function useHeldEnd(
  hovered: EndSide | null,
  open: boolean,
  arriving: ReadonlySet<string>,
  sessions: readonly Session[],
) {
  const t = useT();
  const services = usePanelServices();
  const held = services?.held;
  const [view, setView] = useState(EMPTY);
  useEffect(() => {
    if (!held) return;
    let live = true;
    // The first answer may come after a change that was heard meanwhile.
    let heard = false;
    const stop = held.subscribe((next) => {
      heard = true;
      setView(next);
    });
    held.state().then(
      (next) => live && !heard && setView(next),
      () => {},
    );
    return () => {
      live = false;
      stop();
    };
  }, [held]);
  const messages = view.messages.filter((message) => !arriving.has(message.id));
  /** Why a click did nothing. Its message may be gone by then: one that was
   * delivered before it could be cancelled leaves at once, and the panel
   * stays to say so, or it would look cancelled. */
  const [failed, setFailed] = useState<{ id: string; reason: string } | null>(
    null,
  );
  const viewing =
    open && hovered === "held" && (messages.length > 0 || failed !== null);
  useEffect(() => {
    if (!held || !viewing) return;
    let live = true;
    const ask = () =>
      held.state().then(
        (next) => live && setView(next),
        () => {},
      );
    void ask();
    const timer = setInterval(ask, REFRESH_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [held, viewing]);

  /** The message whose action is under way: one at a time. */
  const [busy, setBusy] = useState<string | null>(null);
  /** The message whose age was said, and what to do once it is confirmed. */
  const [asked, setAsked] = useState<{
    id: string;
    action: HeldAction;
  } | null>(null);
  const [whole, setWhole] = useState<readonly string[]>([]);
  useEffect(() => {
    if (viewing) return;
    setAsked(null);
    setFailed(null);
    setWhole([]);
  }, [viewing]);

  const act = useCallback(
    async (id: string, action: HeldAction) => {
      if (!held || busy) return;
      setAsked(null);
      setFailed(null);
      setBusy(id);
      try {
        setView(await held.act(id, action));
      } catch (reason) {
        // The person reads that it didn't work; the host's words are for
        // the log.
        console.error("A held message's action failed", action, reason);
        setFailed({
          id,
          reason:
            action === "newSession"
              ? t(
                  "A new session could not be started. The original message is still here.",
                )
              : t("Couldn't do that. Try again."),
        });
        // What it offered is out of date: show what it offers now.
        held.state().then(setView, () => {});
      } finally {
        setBusy(null);
      }
    },
    [held, busy, t],
  );
  /** Goes to the message's session; `done` once it is there. */
  const openSession = async (id: string, done: () => void) => {
    const to = view.messages.find((message) => message.id === id)?.to;
    const session = sessions.find(
      (row) => row.id === to?.sessionId && row.source === to.client,
    );
    setFailed(null);
    const opened =
      to && (await services?.openSession?.(session ?? { id: to.sessionId }));
    if (!to || !services?.openSession || opened === false)
      setFailed({ id, reason: t("This session couldn't be opened.") });
    else done();
  };
  /** A click on an action: an old message's age is said before it goes. */
  const choose = (id: string, action: HeldAction, done: () => void) => {
    const message = view.messages.find((row) => row.id === id);
    if (!message || busy || !message.actions.includes(action)) return;
    if (action === "open") void openSession(id, done);
    else if (
      action === "newSession" ||
      (action === "queue" && Date.now() - message.sentAtMs > OLD_MS)
    )
      setAsked({ id, action });
    else void act(id, action);
  };
  return {
    messages,
    viewing,
    busy,
    asked,
    failed,
    whole,
    choose,
    confirm: () => asked && void act(asked.id, asked.action),
    back: () => setAsked(null),
    toggle: (id: string) =>
      setWhole((ids) =>
        ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id],
      ),
    /** Changes with everything that changes the panel's height. */
    shape: JSON.stringify([
      messages.map(({ id, code, stage, actions }) => [
        id,
        code,
        stage,
        actions,
      ]),
      asked,
      failed,
      whole,
    ]),
  };
}

export type HeldEnd = ReturnType<typeof useHeldEnd>;
