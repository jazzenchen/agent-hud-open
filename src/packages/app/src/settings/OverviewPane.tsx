/* Settings → Overview, the page Settings opens on (owner, 2026-12-12): Agent
 * HUD's own state and its main settings. What needs the person comes first,
 * and only while something does. Then two cards: how Agent HUD is running,
 * a dot each, and the settings a person most likely wants to change, with
 * their values, each row opening its page. A product's rows join the
 * running card: a page with `joins: "overview"` gives rows there. */
import type { ReactNode } from "react";
import type { PanelLayout } from "@agent-hud/protocol";
import { languages } from "@agent-hud/ui/format";
import { useT } from "@agent-hud/ui/format-context";
import { agentItems, brandProblem } from "./brands/agent-items";
import { useBrandRows } from "./brands/use-brand-rows";
import { useLaunchCheck } from "./brands/use-launch-check";
import { SmallButton } from "./SettingsControls";
import { useOpenSettingsPage } from "./SettingsNavigation";
import {
  Column,
  Columns,
  Page,
  Row,
  RowValue,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { ChevronRight } from "lucide-react";

export function OverviewPane({
  snapshot,
  action,
  config,
  layout,
  statusRows,
}: SettingsPaneProps & {
  layout: PanelLayout;
  /** The product's rows for the running card. */
  statusRows?: ReactNode;
}) {
  const t = useT();
  const open = useOpenSettingsPage();
  const found = useBrandRows(snapshot, action);
  const launch = useLaunchCheck();
  const settings = snapshot.settings;
  const items = agentItems(
    t,
    snapshot,
    layout,
    found.rows ?? [],
    launch.check,
  ).filter((item) => !item.absent);
  const problems = items.filter((item) => item.dot === "orange");
  const dot = (tone: string) => (
    <span className={`brand-dot is-${tone}`} aria-hidden />
  );
  // The agents with something Agent HUD adds to them, and those it could not.
  const fitted = (found.rows ?? []).filter(
    (row) => row.here && row.fittings.length > 0,
  );
  const unfitted = fitted.filter(
    (row) => brandProblem(launch.check, row.id) !== null,
  );
  const connected = snapshot.connection.status === "connected";
  const tools = snapshot.connection.localTools;
  /** A settings row: its value, and the page it is on. */
  const setting = (title: string, value: ReactNode, page: string) => (
    <button
      type="button"
      className="overview-setting"
      onClick={() => open?.(page)}
    >
      <Row title={title}>
        <RowValue>{value}</RowValue>
        <ChevronRight size={14} className="overview-chevron" aria-hidden />
      </Row>
    </button>
  );
  const language =
    settings.language === "system" || !settings.language
      ? t("System")
      : (languages.find(([code]) => code === settings.language)?.[1] ??
        settings.language);
  return (
    <Page>
      {/* Only what needs the person: nothing to say while all is well. */}
      {problems.length > 0 && (
        <Section
          anchor="overview-problems"
          title={t("Needs your attention · {{count}}", {
            count: problems.length,
          })}
          plain
        >
          <div className="settings-card overview-problems">
            {problems.map((item) => (
              <Row
                key={item.id}
                icon={dot("orange")}
                title={item.name}
                subtitle={item.dotLabel}
              >
                {open && (
                  <SmallButton onClick={() => open(`agents/${item.id}`)}>
                    {t("Open")}
                  </SmallButton>
                )}
              </Row>
            ))}
          </div>
        </Section>
      )}
      <Columns>
        <Column>
          <Section anchor="overview-status" title={t("Running state")}>
            <Row
              icon={dot(connected ? "green" : "orange")}
              title={t("Background service")}
            >
              <RowValue>
                {connected ? t("Running") : t("Not connected")}
              </RowValue>
            </Row>
            {fitted.length > 0 && (
              <Row
                icon={dot(
                  !launch.check ? "gray" : unfitted.length ? "orange" : "green",
                )}
                title={t("Agent components")}
              >
                <RowValue>
                  {!launch.check
                    ? t("Checking…")
                    : unfitted.length
                      ? t("{{count}} need attention", {
                          count: unfitted.length,
                        })
                      : t("In place for {{count}} agents", {
                          count: fitted.length,
                        })}
                </RowValue>
              </Row>
            )}
            {tools?.supported && (
              <Row
                icon={dot(tools.enabled && tools.listening ? "green" : "gray")}
                title={t("HUD tools")}
              >
                <RowValue>
                  {tools.enabled && tools.listening ? t("Running") : t("Off")}
                </RowValue>
              </Row>
            )}
            {statusRows}
          </Section>
        </Column>
        <Column>
          <Section anchor="overview-settings" title={t("Main settings")}>
            {setting(
              t("When an agent needs approval"),
              settings.autoApprove
                ? t("Allow automatically")
                : t("Ask every time"),
              "agents",
            )}
            {setting(
              t("Wait for an answer"),
              t("{{count}} minutes", {
                count: settings.approvalWaitMinutes ?? 10,
              }),
              "agents",
            )}
            {setting(
              config.hasNotch ? t("Mode") : t("HUD"),
              [
                config.mode === "notch" ? t("Notch") : t("Floating"),
                config.autoHide ? t("Hides when idle") : null,
              ]
                .filter(Boolean)
                .join(" · "),
              "display",
            )}
            {setting(
              t("Appearance"),
              settings.appearance === "light"
                ? t("Light")
                : settings.appearance === "dark"
                  ? t("Dark")
                  : t("System"),
              "general",
            )}
            {setting(
              t("Quota percentage"),
              settings.quotaDisplay === "remaining"
                ? t("Remaining")
                : t("Used"),
              "general",
            )}
            {setting(
              t("Launch at login"),
              (snapshot.connection.system?.launchAtLogin.enabled ??
                settings.launchAtLogin)
                ? t("On")
                : t("Off"),
              "general",
            )}
            {setting(t("Language"), language, "general")}
          </Section>
        </Column>
      </Columns>
    </Page>
  );
}
