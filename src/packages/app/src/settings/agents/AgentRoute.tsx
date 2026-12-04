/* How Agent HUD works with one agent beyond its own files, where that is off
 * until the person turns a route on (`Provider.route`; agents
 * `access::route`). Turning one on shows its notice first and saves the
 * version that was read; turning it off takes effect at once. An agent with
 * one route (Kimi Code's KAP server) has a switch for it, whose subtitle is
 * the route's one-line summary; one with several has a menu. */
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
import { Menu, SmallButton, ToggleRow } from "../SettingsControls";
import { Notice, Row, Section } from "../SettingsPrimitives";
import type { Perform } from "./use-perform";

const OFF = "off";

export function AgentRoute({
  t,
  source,
  action,
  perform,
  pending,
}: {
  t: Translate;
  source: Provider;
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
  const on = route?.on ?? null;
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
  // The program path being written, before it is saved.
  const [written, setWritten] = useState<string | null>(null);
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
  const outdated = named(route.outdated);
  const single = route.choices.length === 1 ? route.choices[0] : null;
  const subtitle =
    named(route.on)?.summary ??
    (outdated
      ? t(
          "Off. The notice for {{route}} has changed. Choose it again to read the new one.",
          { route: outdated.name },
        )
      : t(
          "Off. Choose how Agent HUD works with this agent. You will see the risks before you turn it on.",
        ));

  const choose = (id: string) => {
    if (id === (route.on ?? OFF)) return;
    void perform(async () => {
      const params = { agent: source.id, route: id === OFF ? null : id };
      if (id === OFF) await action("set_agent_route", params);
      else
        setAsking({
          route: id,
          notice: (await action(
            "agent_route_notice",
            params,
          )) as AgentRouteNotice,
        });
    });
  };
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
      setWritten(null);
      await lookAgain();
    });
  const problem = (found: AgentRouteProgram) => {
    const values = { path: found.written ?? "", program: found.name };
    switch (found.problemKind) {
      case "notFullPath":
        return t(
          "{{path}} is not a full path. Write the whole path to the program.",
          values,
        );
      case "missing":
        return t("Nothing is at {{path}}.", values);
      case "folder":
        return t(
          "{{path}} is a folder. Write the path to the program inside it.",
          values,
        );
      case "notProgram":
        return t("{{path}} is not a program this computer can run.", values);
      case "otherProgram":
        return t(
          "{{path}} opens the Antigravity IDE. It is not the {{program}} command line.",
          values,
        );
      default:
        return null;
    }
  };
  const missing = (found: AgentRouteProgram | null | undefined) => {
    if (!found) return null;
    const client = found.client;
    if (found.found)
      // Found through the path the person wrote: say so, with the way back.
      return found.source === "manual" && client ? (
        <Notice
          action={
            <SmallButton
              disabled={pending}
              onClick={() => savePath(client, null)}
            >
              {t("Forget this path")}
            </SmallButton>
          }
        >
          {t("Agent HUD runs {{program}} from the path you wrote: {{path}}", {
            program: found.name,
            path: found.path ?? "",
          })}
        </Notice>
      ) : null;
    const value = written ?? found.written ?? "";
    return (
      <Notice
        tone="warning"
        action={
          <SmallButton disabled={pending} onClick={checkAgain}>
            {t("Check again")}
          </SmallButton>
        }
      >
        {t(
          "{{program}} was not found on this computer. It is a separate program: installing the Antigravity app or the Antigravity IDE does not install it. Install it, then choose Check again. Agent HUD finds it without a restart.",
          { program: found.name },
        )}{" "}
        <a href={found.install} target="_blank" rel="noreferrer">
          {t("How to install {{program}}", { program: found.name })}
        </a>
        {found.problemKind && <p>{problem(found)}</p>}
        {found.looked && found.looked.length > 0 && (
          <details>
            <summary>{t("Where Agent HUD looked")}</summary>
            <ul className="agents-route-looked">
              {found.looked.map((place) => (
                <li key={place}>
                  <code>{place}</code>
                </li>
              ))}
            </ul>
          </details>
        )}
        {client && (
          <form
            className="agents-route-path"
            onSubmit={(event) => {
              event.preventDefault();
              savePath(client, value.trim() || null);
            }}
          >
            <label>
              {t(
                "Installed somewhere else? Write the full path to {{program}}:",
                { program: found.name },
              )}
              <input
                type="text"
                value={value}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                disabled={pending}
                onChange={(event) => setWritten(event.target.value)}
              />
            </label>
            <SmallButton
              disabled={pending || value.trim() === (found.written ?? "")}
              onClick={() => savePath(client, value.trim() || null)}
            >
              {t("Use this path")}
            </SmallButton>
          </form>
        )}
      </Notice>
    );
  };
  const agree = () => {
    if (pending || !asking) return;
    setAsking(null);
    void perform(() =>
      action("set_agent_route", {
        agent: source.id,
        route: asking.route,
        notice: asking.notice.version,
      }),
    );
  };

  return (
    <>
      <Section>
        {single ? (
          <ToggleRow
            title={single.name}
            subtitle={
              outdated
                ? t(
                    "Off. The notice for {{route}} has changed. Turn it on again to read the new one.",
                    { route: outdated.name },
                  )
                : single.summary
            }
            checked={on === single.id}
            disabled={pending}
            change={(value) => choose(value ? single.id : OFF)}
          />
        ) : (
          <Row title={t("Route")} subtitle={subtitle}>
            <Menu
              label={t("Route")}
              value={route.on ?? OFF}
              options={[
                [OFF, t("Off")],
                ...route.choices.map((choice): [string, string] => [
                  choice.id,
                  choice.recommended
                    ? t("{{route}} (recommended)", { route: choice.name })
                    : choice.name,
                ]),
              ]}
              disabled={pending}
              width="auto"
              change={choose}
            />
          </Row>
        )}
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
