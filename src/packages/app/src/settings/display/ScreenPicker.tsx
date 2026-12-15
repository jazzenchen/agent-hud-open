/* Which screen the HUD and Panel pages set up, first on either page so it is
 * plain whom everything under it is for. Shown only with several screens. */
import type { Translate } from "@agent-hud/ui/format";
import type { NativeHUDMonitor } from "../../lib/use-hud-geometry";
import { Menu } from "../SettingsControls";
import { Row, Section } from "../SettingsPrimitives";

export function screenName(monitor: NativeHUDMonitor, t: Translate) {
  return monitor.name || t("Screen {{number}}", { number: monitor.index + 1 });
}

export function ScreenPicker({
  t,
  monitors,
  selectedScreenId,
  onSelectScreen,
}: {
  t: Translate;
  monitors: NativeHUDMonitor[];
  selectedScreenId: string;
  onSelectScreen: (id: string) => void;
}) {
  if (monitors.length < 1) return null;
  const isAll = selectedScreenId === "all";
  return (
    <Section>
      <Row
        anchor="screen-picker"
        title={t("Screen")}
        subtitle={
          isAll
            ? t("Shared defaults for every screen unless overridden.")
            : t("Overrides only this screen; unset fields follow All screens.")
        }
      >
        <Menu
          label={t("Screen")}
          value={selectedScreenId}
          options={[
            ["all", t("All screens (Default)")],
            ...monitors.map((monitor): [string, string] => [
              monitor.screenId,
              screenName(monitor, t),
            ]),
          ]}
          change={onSelectScreen}
          width={220}
        />
      </Row>
    </Section>
  );
}
