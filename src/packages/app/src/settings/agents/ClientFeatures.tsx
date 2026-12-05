/* What one agent uses of Agent HUD, each turned on or off for it alone, in
 * two cards. Approvals: answers in the HUD, what happens when it needs
 * approval, and the switches only some agents have beneath them. What it
 * uses: live status and its reminders, messages where its plugin carries
 * them, and what Agent HUD puts into the agent (its plugin first, HUD tools
 * last). Live status, answers and approving automatically follow the
 * setting for every agent until they are set here, and what is set here
 * wins. Messages need the switch for every agent, since they go between
 * agents. Each is saved under a client's id, as before the agents had one
 * row each: a switch here is on while it is on for any of the agent's
 * clients, and changing it writes every one of them. */
import type {
  ClientRow,
  NativeMethod,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import type { useClientInstalls } from "./ClientInstalls";
import { Segments, ToggleRow } from "../SettingsControls";
import { Pill, Row, Section } from "../SettingsPrimitives";
import { ClosedFeature } from "./ClosedFeature";
import {
  can as clientCan,
  liveOn,
  messagesKey,
  switchForAll,
  switchedOn,
} from "./features";
import type { Perform } from "./use-perform";

export function ClientFeatures({
  t,
  snapshot,
  clients,
  action,
  preferences,
  onPreferences,
  perform,
  pending,
  installs,
}: {
  t: Translate;
  snapshot: Snapshot;
  /** The agent's clients, each once; never empty. */
  clients: ClientRow[];
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  preferences: Record<string, SourcePreferences>;
  onPreferences: (source: string, patch: SourcePreferences) => Promise<unknown>;
  perform: Perform;
  pending: boolean;
  /** The agent's plugin, a product's rows and HUD tools. */
  installs: ReturnType<typeof useClientInstalls>;
}) {
  const settings = snapshot.settings;
  const set = (key: string, value: unknown) =>
    void perform(() => action("set_setting", { key, value }));
  const everywhere = t("Turned off for every agent.");
  const offHere = t("Turn on Enabled first.");
  const client = clients[0];
  const ids = clients.map((row) => row.id);
  const can = (feature: Parameters<typeof clientCan>[1]) =>
    clients.some((row) => clientCan(row, feature));
  const on = clients.some((row) => row.enabled);
  const live = clients.some((row) => liveOn(row, snapshot, preferences));
  const reminders = ids.some((id) => preferences[id]?.reminders !== false);
  const answer = ids.some((id) => switchedOn(settings, "answer", id));
  const auto = ids.some((id) => switchedOn(settings, "autoApprove", id));
  const each = async (patch: SourcePreferences) => {
    for (const id of ids) await onPreferences(id, patch);
  };
  const closed = (feature: "answer" | "talk") =>
    clients.find((row) => row.closedFeatures?.[feature])?.closedFeatures?.[
      feature
    ];
  const optIn = settings.optInApprovals ?? [];
  const messages = messagesKey(client);
  const why = (everywhereOn: boolean) =>
    !on ? offHere : !everywhereOn ? everywhere : undefined;
  // Live status and answers need Agent HUD's hooks in the agents; turning
  // either on here puts them in, as the switch for every agent does.
  const hooks = snapshot.connection.clientHooks;
  const withHooks = async (value: boolean) => {
    if (
      value &&
      !settings.clientHooks &&
      hooks?.supported === true &&
      hooks.installable === true
    )
      await action("set_setting", { key: "clientHooks", value: true });
  };
  const switchHere = (feature: "answer" | "autoApprove", value: boolean) =>
    void perform(async () => {
      for (const [key, list] of switchForAll(settings, feature, ids, value))
        await action("set_setting", { key, value: list });
      if (feature === "answer") await withHooks(value);
    });
  if (
    !installs.plugin &&
    !(["live", "answer", "talk", "tools"] as const).some(can)
  )
    return null;

  const approvals = can("answer") || closed("answer");
  return (
    <>
      {approvals && (
        <Section title={t("Approvals")}>
          <ClosedFeature
            title={t("Answer in the HUD")}
            reason={closed("answer")}
          />
          {can("answer") && (
            <ToggleRow
              title={t("Answer in the HUD")}
              checked={on && answer}
              disabled={pending || !on}
              reason={why(true)}
              change={(value) => switchHere("answer", value)}
            />
          )}
          {can("answer") && (
            <Row title={t("When it needs approval")}>
              <Segments
                label={t("When it needs approval")}
                value={on && answer && auto ? "auto" : "ask"}
                options={[
                  ["ask", t("Ask every time")],
                  ["auto", t("Allow automatically")],
                ]}
                disabled={pending || !on || !answer}
                change={(value) => switchHere("autoApprove", value === "auto")}
              />
            </Row>
          )}
          {can("answer") && client.agent === "claude" && (
            <ToggleRow
              title={t("Answer questions")}
              checked={on && answer && settings.claudeAnswers !== false}
              disabled={pending || !on || !answer}
              reason={
                !on
                  ? offHere
                  : !answer
                    ? t("Needs Answer in the HUD.")
                    : undefined
              }
              change={(value) => set("claudeAnswers", value)}
            />
          )}
          {client.agent === "copilot" && (
            <ToggleRow
              title={t("Answer permission requests in the HUD")}
              subtitle={t(
                "Copilot then asks Agent HUD before its own rules and this session's approvals, so every tool call it would run or ask about waits for your answer in the HUD. Runs started with -p, --allow-all-tools, --allow-all or --yolo stay with Copilot.",
              )}
              checked={optIn.includes(client.agent)}
              disabled={pending || !on || !answer}
              reason={
                !on
                  ? offHere
                  : !answer
                    ? t("Needs Answer in the HUD.")
                    : undefined
              }
              change={(value) =>
                set("optInApprovals", [
                  ...optIn.filter((id) => id !== client.agent),
                  ...(value ? [client.agent] : []),
                ])
              }
            />
          )}
        </Section>
      )}
      <Section title={t("What it uses")} footer={installs.note}>
        {installs.plugin}
        {can("live") && (
          <>
            <ToggleRow
              title={t("Live status")}
              checked={on && live}
              disabled={pending || !on}
              reason={why(true)}
              change={(value) =>
                void perform(async () => {
                  await each({ live: value });
                  await withHooks(value);
                })
              }
            />
            <ToggleRow
              title={t("Completion reminders")}
              checked={on && live && reminders}
              disabled={pending || !on || !live}
              reason={
                why(true) ?? (!live ? t("Needs Live status.") : undefined)
              }
              change={(value) => void perform(() => each({ reminders: value }))}
            />
          </>
        )}
        <ClosedFeature title={t("Messages")} reason={closed("talk")} />
        {can("talk") &&
          (messages ? (
            <ToggleRow
              title={t("Send messages")}
              checked={
                on &&
                settings.agentMessages === true &&
                settings[messages] !== false
              }
              disabled={pending || !on || settings.agentMessages !== true}
              reason={why(settings.agentMessages === true)}
              change={(value) => set(messages, value)}
            />
          ) : (
            <Row title={t("Messages")}>
              <Pill>{on && settings.agentMessages ? t("On") : t("Off")}</Pill>
            </Row>
          ))}
        {installs.own}
        {can("tools") &&
          (installs.tools ?? (
            <Row title={t("HUD tools")}>
              <Pill>{on && settings.hudTools ? t("On") : t("Off")}</Pill>
            </Row>
          ))}
      </Section>
    </>
  );
}
