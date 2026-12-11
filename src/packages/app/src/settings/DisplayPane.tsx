/* Settings → HUD: the screen picked at the top, then, for that screen, the
 * resting HUD's style, its usage, what it shows, auto-hide and glow; under
 * More, the fine adjustments and the resets. What the panel that opens from
 * it shows is on the Panel page (./PanelPane). Each section lives in
 * ./display. */
import type { PanelLayout } from "@agent-hud/protocol";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { ToggleRow } from "./SettingsControls";
import {
  Collapsible,
  Column,
  Columns,
  Page,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { GlowSection } from "./display/GlowSection";
import { AutoHideSection } from "./display/RestRows";
import { StyleSection, UsageSection } from "./display/HUDSection";
import { AgentSelection } from "./display/AgentSelection";
import { ResetStyleRows } from "./display/ResetRows";
import { ScreenPicker, selectedScreenName } from "./display/ScreenPicker";
import { displayControls } from "./display/controls";

export function DisplayPane({
  snapshot,
  active = true,
  config: supplied,
  update,
  monitors = [],
  selectedScreenId,
  onSelectScreen,
}: SettingsPaneProps & {
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  monitors?: NativeHUDMonitor[];
  selectedScreenId: string;
  onSelectScreen: (id: string) => void;
}) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const shared = { config, update, t };
  const { slider, toggle, fadeSlide, pt } = displayControls(shared);
  const screen = selectedScreenName(monitors, selectedScreenId, t);
  // The logos' spacing, where the HUD draws logos.
  const logos =
    config.mode === "simple" || (config.mode === "notch" && config.notchLogos);
  return (
    <Page>
      <ScreenPicker
        t={t}
        monitors={monitors}
        selectedScreenId={selectedScreenId}
        onSelectScreen={onSelectScreen}
      />
      <Columns>
        <Column>
          <StyleSection snapshot={snapshot} active={active} {...shared} />
          <UsageSection {...shared} />
          <Section
            title={t("On this screen")}
            footer={
              config.hidden
                ? t(
                    "Nothing shows here, cards included. The menu bar's Hide HUD still turns it off on every screen.",
                  )
                : undefined
            }
          >
            <ToggleRow
              title={t("Show the HUD on this screen")}
              checked={!config.hidden}
              change={(value) => update({ hidden: !value })}
            />
            {!config.hidden && (
              <>
                <ToggleRow
                  title={t("Messages")}
                  subtitle={t(
                    "Cards for what agents say, and the tail that keeps them.",
                  )}
                  checked={!config.hidesMessages}
                  change={(value) => update({ hidesMessages: !value })}
                />
                <ToggleRow
                  title={t("Requests")}
                  subtitle={t(
                    "Cards that ask you to approve or answer, and the head that keeps them.",
                  )}
                  checked={!config.hidesRequests}
                  change={(value) => update({ hidesRequests: !value })}
                />
                <ToggleRow
                  title={t("Agent messages in flight")}
                  subtitle={t(
                    "The paper plane when one agent messages another.",
                  )}
                  checked={!config.hidesFlights}
                  change={(value) => update({ hidesFlights: !value })}
                />
                <AgentSelection
                  snapshot={snapshot}
                  config={config}
                  update={update}
                  t={t}
                />
              </>
            )}
          </Section>
        </Column>
        <Column>
          <AutoHideSection {...shared} />
          <GlowSection {...shared} />
          <Section
            footer={
              screen
                ? t("Resets change {{screen}} only.", { screen })
                : undefined
            }
          >
            <Collapsible title={t("More")}>
              {logos &&
                slider(
                  "simpleGapScale",
                  t("Logo spacing"),
                  0.1,
                  0.6,
                  0.05,
                  (value) => pt(value * config.simpleSize),
                )}
              {snapshot?.connection.platform === "macos" && !config.hidden && (
                <ToggleRow
                  title={t("Hide in full screen")}
                  subtitle={t(
                    "While an app or video is full screen on this screen. The HUD comes back when it exits.",
                  )}
                  checked={config.hidesInFullScreen}
                  change={(value) => update({ hidesInFullScreen: value })}
                />
              )}
              {fadeSlide("messageFadeSeconds", t("Messages fade every"))}
              {toggle(
                "botLogos",
                t("Bot logos"),
                t("Agents show as bots while they work."),
              )}
              <ResetStyleRows {...shared} />
            </Collapsible>
          </Section>
        </Column>
      </Columns>
    </Page>
  );
}
