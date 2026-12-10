/* Settings → Display: the screen picked at the top, then, for that screen,
 * the resting HUD's style, its usage, auto-hide and glow; what it shows, its
 * panel and what the panel shows of each agent's quota, in what order; then
 * what every screen shares, and the resets. Each section lives in
 * ./display. */
import type { PanelLayout } from "@agent-hud/protocol";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { Menu, ToggleRow } from "./SettingsControls";
import {
  Column,
  Columns,
  Page,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { AllScreensSection } from "./display/AllScreensSection";
import { usesMacWords } from "../lib/host-os";
import { GlowSection } from "./display/GlowSection";
import { AutoHideSection } from "./display/RestRows";
import { StyleSection, UsageSection } from "./display/HUDSection";
import { AgentSelection } from "./display/AgentSelection";
import { PanelSection } from "./display/PanelSection";
import { QuotaBlocks } from "./display/QuotaBlocks";
import { ResetSection } from "./display/ResetSection";

export function DisplayPane({
  snapshot,
  active = true,
  config: supplied,
  update,
  action,
  layout,
  onLayout,
  monitors = [],
  selectedScreenId,
  onSelectScreen,
}: SettingsPaneProps & {
  /** The selected screen's panel layout, and the way to save it. */
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  monitors?: NativeHUDMonitor[];
  selectedScreenId: string;
  onSelectScreen: (id: string) => void;
}) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const screenName = (monitor: NativeHUDMonitor) =>
    monitor.name || t("Screen {{number}}", { number: monitor.index + 1 });
  const selected =
    monitors.length > 1
      ? monitors.find((monitor) => monitor.screenId === selectedScreenId)
      : undefined;
  const several = monitors.length > 1;
  const shared = { config, update, t };
  return (
    <Page>
      {/* First, so it is plain which screen everything under it is for. */}
      {several && (
        <Section>
          <Row
            anchor="screen-picker"
            title={t("Screen")}
            subtitle={t("The screen whose HUD you're setting up.")}
          >
            <Menu
              label={t("Screen")}
              value={selectedScreenId}
              options={monitors.map((monitor) => [
                monitor.screenId,
                screenName(monitor),
              ])}
              change={onSelectScreen}
              width={200}
            />
          </Row>
        </Section>
      )}
      <Columns>
        <Column>
          <StyleSection snapshot={snapshot} active={active} {...shared} />
          <UsageSection {...shared} />
          <AutoHideSection {...shared} />
          <GlowSection {...shared} />
        </Column>
        <Column>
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
                {snapshot?.connection.platform === "macos" && (
                  <ToggleRow
                    title={t("Hide in full screen")}
                    subtitle={t(
                      "While an app or video is full screen on this screen. The HUD comes back when it exits.",
                    )}
                    checked={config.hidesInFullScreen}
                    change={(value) => update({ hidesInFullScreen: value })}
                  />
                )}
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
          <PanelSection {...shared} />
          <QuotaBlocks
            t={t}
            snapshot={snapshot}
            action={action}
            layout={layout}
            onLayout={onLayout}
          />
          <AllScreensSection mac={usesMacWords(snapshot)} {...shared} />
          <ResetSection
            {...shared}
            screenName={selected ? screenName(selected) : undefined}
          />
        </Column>
      </Columns>
    </Page>
  );
}
