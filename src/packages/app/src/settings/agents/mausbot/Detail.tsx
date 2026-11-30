import { useEffect, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { AgentHeading } from "../AgentHeading";
import { Notice, Page } from "../../SettingsPrimitives";
import { usePerform } from "../use-perform";
import { Tools } from "./Tools";
import { available, nativeMausBot, type Request, type Status } from "./service";

export function MausBotDetail({
  back,
  active,
  messaging,
  live,
  onLive,
  reminders,
  onReminders,
}: {
  back: () => void;
  active: boolean;
  messaging: boolean;
  live: boolean;
  onLive: (live: boolean) => Promise<unknown>;
  reminders: boolean;
  onReminders: (value: boolean) => Promise<unknown>;
}) {
  const t = useT();
  const desktop = available();
  const [status, setStatus] = useState<Status | null>(null);
  const { pending, error, setError, perform } = usePerform();
  const challenge = status?.challenge;

  useEffect(() => {
    if (!desktop || !active) return;
    let here = true;
    void nativeMausBot({ action: "status" }).then(
      (next) => {
        if (here) setStatus(next);
      },
      (failure) => {
        if (here) setError(String(failure));
      },
    );
    return () => {
      here = false;
    };
  }, [desktop, active, setError]);

  useEffect(() => {
    if (!active || !challenge || pending || error) return;
    let here = true;
    // The official login endpoint returns 202 while the app's card is open.
    const timer = window.setTimeout(() => {
      void nativeMausBot({ action: "check" }).then(
        (next) => {
          if (here) setStatus(next);
        },
        async (failure) => {
          const next = await nativeMausBot({ action: "status" }).catch(
            () => null,
          );
          if (!here) return;
          if (next) setStatus(next);
          setError(String(failure));
        },
      );
    }, challenge.intervalMs);
    return () => {
      here = false;
      window.clearTimeout(timer);
    };
  }, [active, challenge, pending, error, setError]);

  const run = (request: Request) =>
    perform(async () => {
      try {
        setStatus(await nativeMausBot(request));
      } catch (failure) {
        const current = await nativeMausBot({ action: "status" }).catch(
          () => null,
        );
        if (current) setStatus(current);
        throw failure;
      }
    });

  return (
    <Page>
      {!desktop ? (
        <>
          <AgentHeading source="mausbot" name="MausBot" back={back} />
          <Notice>
            {t("MausBot setup is available in the Agent HUD desktop app.")}
          </Notice>
        </>
      ) : (
        <Tools
          back={back}
          active={active}
          status={status}
          pending={pending}
          error={error}
          messaging={messaging}
          live={live}
          setLive={(value) => void perform(() => onLive(value))}
          reminders={reminders}
          setReminders={(value) => void perform(() => onReminders(value))}
          run={run}
        />
      )}
    </Page>
  );
}
