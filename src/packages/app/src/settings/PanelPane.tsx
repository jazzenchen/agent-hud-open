/* Settings → Panel: what opens from the HUD on the selected screen. How it
 * opens and closes; its sections, their order and density; each agent's
 * quota block and its place (an agent's accounts and windows are on its
 * Quota page). */
import type { DesktopWidget, PanelLayout } from "@agent-hud/protocol";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { usesMacWords } from "../lib/host-os";
import {
  Column,
  Columns,
  Page,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { PanelSection } from "./display/PanelSection";
import {
  DesktopWidgetsSection,
  PanelSurfaceSection,
  type WidgetActions,
} from "./display/PanelSurfaceSection";
import { QuotaBlocks } from "./display/QuotaBlocks";
import { ScreenPicker } from "./display/ScreenPicker";
import { displayControls } from "./display/controls";

export function PanelPane({
  snapshot,
  config: supplied,
  update,
  layout,
  onLayout,
  monitors = [],
  selectedScreenId,
  onSelectScreen,
  hasPanelSurfaceOverrides = false,
  widgets = [],
  widgetActions,
}: SettingsPaneProps & {
  /** The selected screen's panel layout, and the way to save it. */
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  monitors?: NativeHUDMonitor[];
  selectedScreenId: string;
  onSelectScreen: (id: string) => void;
  hasPanelSurfaceOverrides?: boolean;
  widgets?: DesktopWidget[];
  widgetActions?: WidgetActions;
}) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const isAll = selectedScreenId === "all";
  const shared = { config, update, t };
  const { slider, toggle, ms } = displayControls(shared);
  const mac = usesMacWords(snapshot);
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
          <PanelSurfaceSection
            {...shared}
            isAll={isAll}
            hasOverride={hasPanelSurfaceOverrides}
          />
          <Section title={t("Opening")} footer={t("Applies to every screen.")}>
            {toggle(
              "requiresOptionToOpen",
              mac ? t("Press Option to open") : t("Press Alt to open"),
              t("Hovering alone leaves the panel closed."),
            )}
            {toggle(
              "openImmediatelyAtTop",
              t("Open immediately at the top edge"),
              t("Skips the hover delay."),
            )}
            {slider("hoverDelayMs", t("Hover delay"), 0, 1500, 50, ms)}
            {slider("collapseDelayMs", t("Collapse delay"), 0, 1500, 50, ms)}
          </Section>
          <PanelSection {...shared} />
        </Column>
        <Column>
          <QuotaBlocks
            t={t}
            snapshot={snapshot}
            layout={layout}
            onLayout={onLayout}
          />
          {snapshot.connection.platform === "macos" && widgetActions && (
            <DesktopWidgetsSection
              widgets={widgets}
              monitors={monitors}
              selectedScreenId={selectedScreenId}
              actions={widgetActions}
              t={t}
            />
          )}
        </Column>
      </Columns>
    </Page>
  );
}
