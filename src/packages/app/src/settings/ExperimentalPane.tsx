/* Settings → Experimental: features still being tried out, each in a section
 * of its own. The inspector: the bubble each copy shows at the dock's end,
 * how long it stays, the shortcut that calls its window back, and the
 * browser extension that picks a part of a page for it. Glass: the window
 * lab, for trying the system's glass behind a window. */
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import { CustomAgents } from "./CustomAgents";
import { EventPluginsPane } from "./EventPluginsPane";
import { ToggleRow } from "./SettingsControls";
import { Page, Section, type SettingsPaneProps } from "./SettingsPrimitives";
import { displayControls } from "./display/controls";
import { BrowserRow } from "./experimental/BrowserRow";
import { GlassLabRow } from "./experimental/GlassLabRow";
import { useGlassAvailable } from "../lib/use-glass-available";
import { ShortcutRow } from "./experimental/ShortcutRow";

export function ExperimentalPane({
  action,
  snapshot,
  config: supplied,
  update,
  active = true,
  section,
}: SettingsPaneProps & { section?: string | null }) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const { fadeSlide } = displayControls({ config, update, t });
  const bubble = config.clipboardBubble;
  const browserSupported = ["macos", "linux"].includes(
    snapshot.connection.platform,
  );
  // The window lab, for trying the system's glass; the glass itself is in
  // Display.
  const glass = useGlassAvailable();
  return (
    <Page>
      <Section
        title={t("Inspector")}
        footer={
          browserSupported && config.browserIntegration
            ? t(
                "A pick from the browser extension opens the inspector even when Show after each copy is off.",
              )
            : undefined
        }
      >
        <ToggleRow
          title={t("Show after each copy")}
          subtitle={t(
            "Point at the bubble to send what you copied to an agent session.",
          )}
          checked={bubble}
          change={(value) => update({ clipboardBubble: value })}
        />
        {bubble && fadeSlide("clipboardFadeSeconds", t("Fades after"))}
        {bubble && (
          <ShortcutRow
            value={config.clipboardShortcut}
            change={(value) => update({ clipboardShortcut: value })}
            t={t}
          />
        )}
        {browserSupported && (
          <BrowserRow
            active={active}
            t={t}
            enabled={config.browserIntegration}
            change={(browserIntegration) => update({ browserIntegration })}
          />
        )}
      </Section>
      {glass && (
        <Section title={t("Glass")}>
          {/* Either of the glass's two styles, never a mix: Liquid Glass's
              on a Mac, Acrylic tinted with the look or nearly not on
              Windows. */}
          <GlassLabRow t={t} />
        </Section>
      )}
      <CustomAgents
        reveal={section === "custom-agents"}
        action={action}
        nativePicker={snapshot.connection.platform === "macos"}
      />
      <EventPluginsPane action={action} />
    </Page>
  );
}
