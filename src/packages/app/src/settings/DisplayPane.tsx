/* Settings → HUD: the screen picked at the top, then, for that screen, the
 * resting HUD's style, its usage, what it shows, auto-hide and glow. What
 * the panel that opens from it shows is on the Panel page (./PanelPane).
 * Each section lives in ./display. */
import type { PanelLayout } from "@agent-hud/protocol";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import { usesMacWords } from "../lib/host-os";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { ToggleRow } from "./SettingsControls";
import {
  Column,
  Columns,
  Page,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { GlowSection } from "./display/GlowSection";
import { AutoHideSection } from "./display/RestRows";
import { StyleSection, UsageSection } from "./display/HUDSection";
import { HUDSurfaceSection } from "./display/PanelSurfaceSection";
import { AgentSelection } from "./display/AgentSelection";
import { ScreenPicker } from "./display/ScreenPicker";
import { displayControls } from "./display/controls";

export function DisplayPane({
  snapshot,
  active = true,
  config: supplied,
  update,
  monitors = [],
  selectedScreenId,
  onSelectScreen,
  hasHudOverrides = false,
}: SettingsPaneProps & {
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  monitors?: NativeHUDMonitor[];
  selectedScreenId: string;
  onSelectScreen: (id: string) => void;
  hasHudOverrides?: boolean;
}) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const mac = usesMacWords(snapshot);
  const isAll = selectedScreenId === "all";
  const shared = { config, update, t };
  const { fadeSlide } = displayControls(shared);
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
          <StyleSection
            snapshot={snapshot}
            active={active}
            isAll={isAll}
            hasHudOverrides={hasHudOverrides}
            {...shared}
          />
          <HUDSurfaceSection {...shared} />
          <UsageSection isAll={isAll} {...shared} />
          <Section
            title={isAll ? t("Visible on screens") : t("On this screen")}
            footer={
              !isAll && config.hidden
                ? mac
                  ? t(
                      "Nothing shows here, cards included. The menu bar's Hide HUD still turns it off on every screen.",
                    )
                  : t(
                      "Nothing shows here, cards included. The tray's Hide HUD still turns it off on every screen.",
                    )
                : undefined
            }
          >
            {!isAll && (
              <ToggleRow
                title={t("Show the HUD on this screen")}
                checked={!config.hidden}
                change={(value) => update({ hidden: !value })}
              />
            )}
            {(isAll || !config.hidden) && (
              <>
                {!isAll && snapshot?.connection.platform === "macos" && (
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
                {!config.hidesMessages && (
                  <>
                    {fadeSlide("messageFadeSeconds", t("Messages fade every"))}
                    <ToggleRow
                      title={t("Quota alerts")}
                      subtitle={t(
                        "Cards when a quota runs low or resets, or an account gets resets.",
                      )}
                      checked={!config.hidesQuotaAlerts}
                      change={(value) => update({ hidesQuotaAlerts: !value })}
                    />
                  </>
                )}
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
        </Column>
      </Columns>
    </Page>
  );
}
