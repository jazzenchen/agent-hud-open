/* The settings most people change, once for every agent, at the top of the
 * Agents page: what happens when an agent needs approval and where its
 * requests are answered. How long a request waits and live status are
 * behind More. An agent set on its own page keeps that
 * setting. Live status and answers need Agent HUD's hooks in the agents:
 * turning either on puts them in, and they come out once no agent uses
 * either, so the hooks are never a switch of their own. */
import type {
  NativeMethod,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import {
  Menu,
  Segments,
  SmallButton,
  ToggleRow,
  Unavailable,
} from "../SettingsControls";
import { MoreRows, Notice, Pill, Row, Section } from "../SettingsPrimitives";
import { uses } from "./features";
import { usePerform } from "./use-perform";

export function QuickSettings({
  t,
  snapshot,
  preferences,
  action,
}: {
  t: Translate;
  snapshot: Snapshot;
  preferences: Record<string, SourcePreferences>;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
}) {
  const { pending, error, perform } = usePerform();
  const settings = snapshot.settings;
  const live = settings.liveStatus !== false;
  const answer = settings.answerInHud !== false;
  // Some agent answers in the HUD: by default, or turned on on its own page.
  const answering = answer || (settings.answerOn ?? []).length > 0;
  const hooks = snapshot.connection.clientHooks;
  const set = (key: string, value: unknown) =>
    action("set_setting", { key, value });
  // Why the hooks can't go in here, when they can't.
  const blocked =
    hooks?.supported !== true
      ? t("This system doesn't support client hooks.")
      : hooks.installable !== true
        ? t("Needs Agent HUD at its approved installation location.")
        : null;
  // Whether any agent that is on uses live status or answers with these
  // settings. Right after live status is turned off for every agent, the
  // agents' live status still shows the old default, so the hooks stay in
  // until answers are turned off too.
  const hooksUsed = (next: Snapshot["settings"]) =>
    (snapshot.clients ?? []).some(
      (client) =>
        client.enabled &&
        (["live", "answer"] as const).some((feature) =>
          uses(client, feature, { ...snapshot, settings: next }, preferences),
        ),
    );
  const change = (key: "liveStatus" | "answerInHud", value: boolean) =>
    void perform(async () => {
      await set(key, value);
      const wanted = hooksUsed({ ...settings, [key]: value });
      if (!blocked && wanted !== settings.clientHooks)
        await set("clientHooks", wanted);
    });
  const hooksMissing = hooksUsed(settings) && !settings.clientHooks;
  const approval = t("When an agent needs approval");

  return (
    <Section
      anchor="agent-features"
      title={t("Quick settings")}
      subtitle={t("For every agent")}
      footer={
        hooks?.notice ?? t("An agent set on its own page keeps that setting.")
      }
    >
      <Row
        title={
          settings.autoApprove === true ? (
            <>
              {approval} <Pill tone="orange">{t("Caution")}</Pill>
            </>
          ) : (
            approval
          )
        }
        subtitle={
          settings.autoApprove === true
            ? t(
                "Permission requests are allowed without asking. Questions and plans still wait for you.",
              )
            : undefined
        }
      >
        <Segments
          label={approval}
          value={answering && settings.autoApprove === true ? "auto" : "ask"}
          options={[
            ["ask", t("Ask every time")],
            ["auto", t("Allow automatically")],
          ]}
          disabled={pending || !answering}
          change={(value) =>
            void perform(() => set("autoApprove", value === "auto"))
          }
        />
      </Row>
      <ToggleRow
        title={t("Answer approvals in the HUD and on your phone")}
        checked={answer}
        disabled={pending}
        change={(value) => change("answerInHud", value)}
      />
      <MoreRows label={t("More")}>
        {answering && (
          <Row
            title={t("Wait for an answer")}
            subtitle={t("Then the request goes back to the client.")}
          >
            <Menu
              label={t("Wait for an answer")}
              value={String(settings.approvalWaitMinutes ?? 10)}
              options={[1, 3, 5, 10, 30, 60].map((minutes) => [
                String(minutes),
                t("{{count}} minutes", { count: minutes }),
              ])}
              disabled={pending}
              change={(value) =>
                void perform(() => set("approvalWaitMinutes", Number(value)))
              }
            />
          </Row>
        )}
        <ToggleRow
          title={t("Live status")}
          subtitle={t(
            "Who's working and who's waiting, and a note when they're done.",
          )}
          checked={live}
          disabled={pending}
          change={(value) => change("liveStatus", value)}
        />
      </MoreRows>
      {hooksMissing && (
        <Notice
          action={
            blocked ? (
              <Unavailable reason={blocked}>
                <SmallButton disabled>{t("Add hooks")}</SmallButton>
              </Unavailable>
            ) : (
              <SmallButton
                variant="default"
                disabled={pending}
                onClick={() => void perform(() => set("clientHooks", true))}
              >
                {t("Add hooks")}
              </SmallButton>
            )
          }
        >
          {t("Live status and answers need Agent HUD's hooks in your agents.")}
        </Notice>
      )}
      {error && <Notice tone="error">{error}</Notice>}
    </Section>
  );
}
