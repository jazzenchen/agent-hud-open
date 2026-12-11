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
  if (monitors.length < 2) return null;
  return (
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
            screenName(monitor, t),
          ])}
          change={onSelectScreen}
          width={200}
        />
      </Row>
    </Section>
  );
}

/** The screen a page's changes are for, named only when there are several
 * to tell apart. */
export function selectedScreenName(
  monitors: NativeHUDMonitor[],
  selectedScreenId: string,
  t: Translate,
): string | undefined {
  const selected =
    monitors.length > 1
      ? monitors.find((monitor) => monitor.screenId === selectedScreenId)
      : undefined;
  return selected ? screenName(selected, t) : undefined;
}
