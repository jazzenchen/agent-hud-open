import { invoke, isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { emit } from "@tauri-apps/api/event";
import { guideEvents } from "../guide/use-hud-guide";
import {
  Menu,
  Segments,
  Slide,
  SmallButton,
  ToggleRow,
} from "./SettingsControls";
import { GlassRow } from "./display/GlassRow";
import { BackgroundImageRow, ColorblindRow } from "./AppearanceExtras";
import { languages } from "@agent-hud/ui/format";
import { indexingText, runTime } from "@agent-hud/ui/text/indexing";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import {
  Notice,
  Column,
  Columns,
  Page,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { usePending } from "./use-pending";
import { usesMacWords } from "../lib/host-os";

const appearanceKeys = ["appearance", "language"];
const usageKeys = ["quotaDisplay", "reindex"];
const startupKeys = ["launchAtLogin", "silentStart", "showMenuBarIcon"];

export function GeneralPane({
  snapshot,
  config,
  update,
  action,
}: SettingsPaneProps) {
  useEffect(() => {
    if (isTauri())
      void invoke("native_system_status").catch((error) =>
        console.warn("System preferences could not be refreshed", error),
      );
  }, []);
  const t = useT();
  const { language } = useFormat();
  const progress = indexingText(snapshot.indexing, language);
  const previous = snapshot.indexing?.lastDurationMs;
  const mac = usesMacWords(snapshot);
  const { pending, error, run } = usePending();
  const [savedKey, setSavedKey] = useState("");
  const [saveError, setSaveError] = useState<string | null>(null);

  /** Optimistic settings save directly without blocking sibling controls. */
  const save = (key: string, value: unknown) => {
    setSavedKey(key);
    setSaveError(null);
    void action("set_setting", { key, value }).catch((failure) => {
      setSaveError(
        failure instanceof Error ? failure.message : String(failure),
      );
    });
  };
  const setting = (key: string) => (value: unknown) => save(key, value);
  const activeError = saveError ?? error;
  const problem = (keys: string[]) =>
    activeError && keys.includes(savedKey) ? (
      <Notice tone="error">{activeError}</Notice>
    ) : null;

  const settings = snapshot.settings;
  const login = snapshot.connection.system?.launchAtLogin;
  const loginReason = login?.supported
    ? undefined
    : t("Launch at login isn't available in this build.");
  // Only states the person can act on; other notices are platform plumbing.
  const loginNote = !login?.supported
    ? null
    : login.status === "requires-approval"
      ? t("Allow it in System Settings → General → Login Items.")
      : login.status === "unavailable" && login.notice
        ? t("This build can't find the login service.")
        : null;

  return (
    <Page>
      <Columns>
        <Column>
          <Section title={t("Appearance & language")}>
            {/* The windows' and the menu bar's; the HUD and the panel set
                their own on their pages. */}
            <Row
              title={t("Appearance")}
              subtitle={
                mac
                  ? t(
                      "Windows and the menu bar. The HUD and the panel set their own.",
                    )
                  : t(
                      "Windows and the tray. The HUD and the panel set their own.",
                    )
              }
            >
              <Segments
                label={t("Appearance")}
                value={settings.appearance}
                options={[
                  ["system", t("System")],
                  ["light", t("Light")],
                  ["dark", t("Dark")],
                ]}
                change={setting("appearance")}
              />
            </Row>
            <GlassRow config={config} update={update} t={t} />
            <Slide
              title={t("Window transparency")}
              value={config.windowTransparency ?? 0}
              min={0}
              max={1}
              step={0.05}
              format={(value) => `${Math.round(value * 100)}%`}
              change={(value) => update({ windowTransparency: value })}
            />
            <Row title={t("Language")}>
              <Menu
                label={t("Language")}
                value={
                  // Settings before 0.7 stored Simplified Chinese as "zh-CN".
                  settings.language === "zh-CN" ? "zh-Hans" : settings.language
                }
                options={[
                  ["system", t("System")],
                  ...languages.map(([code, name]): [string, string] => [
                    code,
                    name,
                  ]),
                ]}
                change={setting("language")}
              />
            </Row>
            <BackgroundImageRow snapshot={snapshot} action={action} />
            <ColorblindRow snapshot={snapshot} action={action} />
            {problem(appearanceKeys)}
          </Section>
          <Section title={t("Usage display")}>
            <Row title={t("Quota percentage")}>
              <Segments
                label={t("Quota percentage")}
                value={settings.quotaDisplay ?? "consumed"}
                options={[
                  ["consumed", t("Used")],
                  ["remaining", t("Remaining")],
                ]}
                change={setting("quotaDisplay")}
              />
            </Row>
            <Row
              title={t("Usage history")}
              subtitle={
                progress ? (
                  <>
                    {progress.status ?? progress.title}
                    {progress.recent && (
                      <div style={{ overflowWrap: "anywhere" }}>
                        {progress.recent}
                      </div>
                    )}
                  </>
                ) : (
                  <>
                    {t(
                      "Reread all local logs to rebuild token and cost totals. This may take a while.",
                    )}
                    {previous != null && (
                      <div>
                        {t("Last run: {{time}}", { time: runTime(previous) })}
                      </div>
                    )}
                  </>
                )
              }
            >
              <SmallButton
                disabled={pending || Boolean(snapshot.indexing?.kind)}
                onClick={() => {
                  setSavedKey("reindex");
                  void run(() => action("reindex"));
                }}
              >
                {snapshot.indexing?.kind ? t("Indexing…") : t("Reindex")}
              </SmallButton>
            </Row>
            {problem(usageKeys)}
          </Section>
        </Column>
        <Column>
          <Section title={mac ? t("Startup & menu bar") : t("Startup & tray")}>
            <ToggleRow
              title={t("Launch at login")}
              checked={login?.enabled ?? settings.launchAtLogin}
              disabled={pending || !login?.supported}
              reason={loginReason}
              change={setting("launchAtLogin")}
            />
            {loginNote && <Notice tone="warning">{loginNote}</Notice>}
            <ToggleRow
              title={t("Start silently")}
              subtitle={t(
                "Keep Settings closed at launch and run in the background.",
              )}
              checked={settings.silentStart === true}
              change={setting("silentStart")}
            />
            <ToggleRow
              title={mac ? t("Show menu bar icon") : t("Show tray icon")}
              checked={settings.showMenuBarIcon !== false}
              change={setting("showMenuBarIcon")}
            />
            {problem(startupKeys)}
          </Section>
          <Section title={t("Help")}>
            <Row
              title={t("Getting started")}
              subtitle={t("Walk through the HUD and its key settings again.")}
            >
              <SmallButton onClick={() => void emit(guideEvents.open, "tour")}>
                {t("Start again")}
              </SmallButton>
            </Row>
          </Section>
        </Column>
      </Columns>
    </Page>
  );
}
