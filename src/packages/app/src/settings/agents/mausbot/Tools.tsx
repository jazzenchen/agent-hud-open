import { useEffect, useRef, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { ToggleRow } from "../../SettingsControls";
import { Pill, Row, Section } from "../../SettingsPrimitives";
import { StatusRow } from "../../agent-plugins/rows";
import { AgentHeading } from "../AgentHeading";
import { Address } from "./Address";
import { Challenge } from "./Challenge";
import {
  defaultUrl,
  nativeMausBot,
  type Request,
  type Status,
} from "./service";

interface Discovery {
  url: string;
  online?: boolean;
  error?: string;
}

export function Tools({
  back,
  active,
  status,
  pending,
  error,
  messaging,
  live,
  setLive,
  reminders,
  setReminders,
  run,
}: {
  back: () => void;
  active: boolean;
  status: Status | null;
  pending: boolean;
  error: string | null;
  messaging: boolean;
  live: boolean;
  setLive: (value: boolean) => void;
  reminders: boolean;
  setReminders: (value: boolean) => void;
  run: (request: Request) => Promise<boolean>;
}) {
  const t = useT();
  const [override, setOverride] = useState<string | null>(null);
  const [lookup, setLookup] = useState({ url: defaultUrl });
  const [found, setFound] = useState<Discovery | null>(null);
  const connectionSection = useRef<HTMLDivElement>(null);
  const { connection, challenge, toolsRegistered, revokePending } =
    status ?? {};
  const address = connection?.url ?? override ?? status?.url ?? defaultUrl;
  const local = address.trim();
  const discovery = found?.url === local ? found : null;
  const connected = connection?.online ?? false;
  const enabled = Boolean(connection && !connection.paused);
  const canInstall = Boolean(
    status && local && !revokePending && (!connection || enabled),
  );
  const messageReason = !connection
    ? t("Connect MausBot first.")
    : !enabled
      ? t("Turn on Enabled first.")
      : !messaging
        ? t("Turned off for every agent.")
        : !toolsRegistered
          ? t("Add HUD tools first.")
          : !connected
            ? t("MausBot is unavailable.")
            : undefined;
  const discovering =
    !connection && discovery !== null && !discovery.online && !discovery.error;

  const hasConnection = Boolean(connection);
  const waitingForApproval = Boolean(challenge);
  useEffect(() => {
    if (!active || hasConnection || waitingForApproval || lookup.url !== local)
      return;
    let here = true;
    setFound({ url: local });
    void nativeMausBot<unknown>({ action: "discover", url: local }).then(
      () => {
        if (here) setFound({ url: local, online: true });
      },
      (error) => {
        if (here) setFound({ url: local, error: String(error) });
      },
    );
    return () => {
      here = false;
    };
  }, [active, hasConnection, waitingForApproval, local, lookup]);

  const find = () => {
    if (!local) return;
    if (connection || !status) void run({ action: "status" });
    if (!connection) setLookup({ url: local });
  };
  const finding = pending || discovering;
  const installTools = () =>
    void run({
      action: "install",
      url: local,
    });
  const changeEnabled = (value: boolean) => {
    if (connection) {
      void run({ action: "set_paused", paused: !value });
    } else if (canInstall && !finding) {
      installTools();
    } else {
      connectionSection.current?.focus();
      if (!finding && !discovery && local) find();
    }
  };
  const install = {
    id: "install",
    label: t(toolsRegistered ? "Update HUD tools" : "Add HUD tools"),
    unavailable:
      connection && !enabled ? t("Turn on Enabled first.") : undefined,
  };
  const action = revokePending
    ? { id: "revoke", label: t("Retry revocation") }
    : challenge || toolsRegistered
      ? null
      : install;
  const discoveryNotice = connection
    ? status?.notice
    : (discovery?.error ?? status?.notice);
  const translateError = (message: string) =>
    message
      .split("\n")
      .map((line) => t(line))
      .join("\n");

  const connectionRows = (
    <Section title={t("Connection")}>
      <Address
        address={address}
        detail={connection?.url ?? (challenge ? status?.url : undefined)}
        editable={!connection && !challenge}
        waiting={Boolean(challenge)}
        connected={Boolean(connection)}
        finding={finding}
        pending={pending}
        find={find}
        change={setOverride}
      />
      {discoveryNotice && <Row title={translateError(discoveryNotice)} />}
    </Section>
  );
  return (
    <>
      <AgentHeading
        source="mausbot"
        name="MausBot"
        back={back}
        refresh={find}
        refreshLabel={t("Refresh MausBot")}
        pending={finding || Boolean(challenge)}
      />
      <Section>
        <ToggleRow
          title={t("Enabled")}
          subtitle={
            !connection &&
            !challenge &&
            t(
              canInstall
                ? "Enabling requests temporary administrator access to install HUD tools. Confirm once in MausBot."
                : "Connect MausBot first.",
            )
          }
          checked={enabled}
          disabled={pending || waitingForApproval || Boolean(revokePending)}
          change={changeEnabled}
        />
      </Section>
      <Section
        title={t("What it uses")}
        footer={
          connection &&
          t(
            "Turning off MausBot keeps the connection. To remove the registered tools, use MausBot tool settings.",
          )
        }
      >
        <ToggleRow
          title={t("Live status")}
          checked={enabled && live}
          disabled={!enabled || pending}
          reason={!enabled ? t("Turn on Enabled first.") : undefined}
          change={setLive}
        />
        <ToggleRow
          title={t("Completion reminders")}
          checked={enabled && live && reminders}
          disabled={!enabled || !live || pending}
          change={setReminders}
        />
        <Row title={t("Messages")} subtitle={messageReason}>
          <Pill>{t(messageReason ? "Off" : "On")}</Pill>
        </Row>
        <StatusRow
          title={t("HUD tools")}
          tag="MCP"
          subtitle={t(
            toolsRegistered
              ? "Shared HUD tools are ready for MausBot bots that use the default tool settings. Agent HUD keeps chat-only access."
              : "Confirm once in MausBot to install shared HUD tools. New bots using the default tool settings inherit them.",
          )}
          state={{
            tone: error
              ? "failed"
              : toolsRegistered && connected && enabled
                ? "working"
                : toolsRegistered && !connected
                  ? "attention"
                  : "off",
            status: t(
              error
                ? "Error"
                : toolsRegistered
                  ? !enabled
                    ? "Off"
                    : !connected
                      ? "Unavailable"
                      : "Ready"
                  : "Not added",
            ),
            action,
            busy: pending
              ? t("Working…")
              : challenge
                ? t("Waiting for approval")
                : null,
            menu: connection
              ? [
                  ...(toolsRegistered && canInstall
                    ? [{ id: "install", label: t("Check or repair HUD tools") }]
                    : []),
                  {
                    id: "disconnect",
                    label: t("Disconnect"),
                    destructive: true,
                  },
                ]
              : [],
            next: null,
          }}
          error={error && translateError(error)}
          t={t}
          onAction={(id) => {
            if (id === "install" && canInstall) installTools();
            if (id === "revoke") void run({ action: "retry_revoke" });
            if (id === "disconnect") void run({ action: "disconnect" });
          }}
        />
        {challenge && (
          <Challenge
            challenge={challenge}
            error={error}
            pending={pending}
            run={run}
          />
        )}
      </Section>
      <div ref={connectionSection} tabIndex={-1}>
        {connectionRows}
      </div>
    </>
  );
}
