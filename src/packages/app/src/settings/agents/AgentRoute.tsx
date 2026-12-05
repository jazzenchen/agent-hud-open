/* How Agent HUD works with one agent beyond its own files, where that is off
 * until the person turns a route on (`Provider.route`; agents
 * `access::route`). Each route is a switch of its own, whose subtitle is the
 * route's one-line summary, and several can be on at once: turning one on
 * shows its own notice first and saves the version that was read; turning
 * it off takes effect at once and leaves the others as they are. */
import { useEffect, useRef, useState } from "react";
import type {
  AgentRouteNotice,
  AgentRouteProgram,
  NativeMethod,
  Provider,
} from "@agent-hud/protocol";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@agent-hud/ui/components/dialog";
import type { Translate } from "@agent-hud/ui/format";
import { SmallButton, ToggleRow } from "../SettingsControls";
import { Section } from "../SettingsPrimitives";
import { RouteProgram } from "./RouteProgram";
import type { Perform } from "./use-perform";

export function AgentRoute({
  t,
  source,
  action,
  perform,
  pending,
  footer,
}: {
  t: Translate;
  source: Provider;
  /** A line under the card: the agent's own order, where it has one. */
  footer?: string;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  perform: Perform;
  pending: boolean;
}) {
  const [asking, setAsking] = useState<{
    route: string;
    notice: AgentRouteNotice;
  } | null>(null);
  const route = source.route;
  // Every route that is on; an older runtime names only the one.
  const all = route?.onAll ?? (route?.on ? [route.on] : []);
  const on = all[0] ?? null;
  // Whether the route that is on finds its command line, looked for again
  // when asked: one installed after Agent HUD started counts at once.
  const [program, setProgram] = useState<AgentRouteProgram | null>(null);
  const latestAction = useRef(action);
  latestAction.current = action;
  // `recheck` has the shell's PATH read again first, as Check again asks.
  const look = (id: string, recheck = false) =>
    latestAction
      .current("agent_route_program", { agent: source.id, route: id, recheck })
      .then((value) => value as AgentRouteProgram | null);
  useEffect(() => {
    let active = true;
    setProgram(null);
    if (on)
      void look(on).then(
        (value) => active && setProgram(value),
        () => undefined,
      );
    return () => {
      active = false;
    };
    // `look` reads the latest action through a ref, so it is no dependency.
  }, [source.id, on]);
  if (!route) return null;
  const named = (id: string | null) =>
    route.choices.find((choice) => choice.id === id);
  const outdated =
    route.outdatedAll ?? (route.outdated ? [route.outdated] : []);
  const turn = (id: string, value: boolean) =>
    void perform(async () => {
      const params = { agent: source.id, route: id };
      if (!value) await action("set_agent_route", { ...params, on: false });
      else
        setAsking({
          route: id,
          notice: (await action(
            "agent_route_notice",
            params,
          )) as AgentRouteNotice,
        });
    });
  const lookAgain = async () => {
    if (asking) {
      const found = await look(asking.route, true);
      setAsking((now) =>
        now && now.route === asking.route
          ? { ...now, notice: { ...now.notice, program: found } }
          : now,
      );
    } else if (on) setProgram(await look(on, true));
  };
  const checkAgain = () => void perform(lookAgain);
  // Saves where the program is, as written (null forgets it), then looks
  // again with it.
  const savePath = (client: string, path: string | null) =>
    void perform(async () => {
      await action("set_program_path", { client, path });
      await lookAgain();
    });
  const missing = (found: AgentRouteProgram | null | undefined) =>
    found ? (
      <RouteProgram
        t={t}
        found={found}
        pending={pending}
        checkAgain={checkAgain}
        savePath={savePath}
      />
    ) : null;
  const agree = () => {
    if (pending || !asking) return;
    setAsking(null);
    void perform(() =>
      action("set_agent_route", {
        agent: source.id,
        route: asking.route,
        on: true,
        notice: asking.notice.version,
      }),
    );
  };

  return (
    <>
      <Section title={t("Which one to use")} footer={footer}>
        {route.choices.map((choice) => (
          <ToggleRow
            key={choice.id}
            title={choice.name}
            tag={
              choice.recommended && route.choices.length > 1
                ? t("Recommended")
                : undefined
            }
            subtitle={
              outdated.includes(choice.id)
                ? t(
                    "Off. The notice for {{route}} has changed. Turn it on again to read the new one.",
                    { route: choice.name },
                  )
                : choice.summary
            }
            checked={all.includes(choice.id)}
            disabled={pending}
            change={(value) => turn(choice.id, value)}
          />
        ))}
        {missing(program)}
      </Section>
      <Dialog
        open={asking !== null}
        onOpenChange={(open) => !open && setAsking(null)}
      >
        <DialogContent
          className="agents-dialog agents-route-dialog"
          showCloseButton={false}
        >
          <DialogHeader>
            <DialogTitle>
              {t("Use {{agent}} through {{route}}?", {
                agent: source.name,
                route: named(asking?.route ?? null)?.name ?? "",
              })}
            </DialogTitle>
            <DialogDescription asChild>
              <div className="agents-route-notice">
                {missing(asking?.notice.program)}
                {asking?.notice.parts.map((part) => (
                  <section key={part.heading}>
                    <h3>{part.heading}</h3>
                    {part.points.map(({ text, source: from }) => (
                      <p key={text}>
                        {text}
                        {from && (
                          <>
                            {" "}
                            <a href={from.url} target="_blank" rel="noreferrer">
                              {from.name}
                            </a>
                          </>
                        )}
                      </p>
                    ))}
                  </section>
                ))}
              </div>
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <SmallButton onClick={() => setAsking(null)}>
              {t("Cancel")}
            </SmallButton>
            <SmallButton variant="default" disabled={pending} onClick={agree}>
              {t("Agree and turn on")}
            </SmallButton>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
