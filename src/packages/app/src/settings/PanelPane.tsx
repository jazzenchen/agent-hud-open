/* Settings → Panel: what opens from the HUD on the selected screen. How it
 * opens; its sections, their order and density; each agent's quota block
 * and its place (an agent's accounts and windows are on its Quota page);
 * under More, the delays and the reset. */
import type { PanelLayout } from "@agent-hud/protocol";
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import type { NativeHUDMonitor } from "../lib/use-hud-geometry";
import { usesMacWords } from "../lib/host-os";
import {
  Collapsible,
  Column,
  Columns,
  Page,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { PanelSection } from "./display/PanelSection";
import { QuotaBlocks } from "./display/QuotaBlocks";
import { ResetLayoutRow } from "./display/ResetRows";
import { ScreenPicker, selectedScreenName } from "./display/ScreenPicker";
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
  const shared = { config, update, t };
  const { slider, toggle, ms } = displayControls(shared);
  const mac = usesMacWords(snapshot);
  const screen = selectedScreenName(monitors, selectedScreenId, t);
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
          <Section title={t("Opening")}>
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
          <Section
            footer={
              screen
                ? t("Resets change {{screen}} only.", { screen })
                : undefined
            }
          >
            <Collapsible title={t("More")}>
              {slider("hoverDelayMs", t("Hover delay"), 0, 1500, 50, ms)}
              {slider("collapseDelayMs", t("Collapse delay"), 0, 1500, 50, ms)}
              <ResetLayoutRow {...shared} />
            </Collapsible>
          </Section>
        </Column>
      </Columns>
    </Page>
  );
}
