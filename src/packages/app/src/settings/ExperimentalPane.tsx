/* Settings → Experimental: features still being tried out, each in a section
 * of its own. The inspector: the bubble each copy shows at the dock's end,
 * how long it stays, the shortcut that calls its window back, and the
 * browser extension that picks a part of a page for it. Glass: the window
 * lab, for trying the system's glass behind a window. */
import { defaultHUDConfig } from "@agent-hud/hud/model";
import { useT } from "@agent-hud/ui/format-context";
import { Segments, ToggleRow } from "./SettingsControls";
import {
  Page,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { displayControls } from "./display/controls";
import { BrowserRow } from "./experimental/BrowserRow";
import { GlassLabRow } from "./experimental/GlassLabRow";
import { useGlassAvailable } from "../lib/use-glass-available";
import { ShortcutRow } from "./experimental/ShortcutRow";

export function ExperimentalPane({
  config: supplied,
  update,
  active = true,
}: SettingsPaneProps) {
  const config = { ...defaultHUDConfig, ...supplied },
    t = useT();
  const { fadeSlide } = displayControls({ config, update, t });
  const bubble = config.clipboardBubble;
  // Glass is on trial here, for every screen, until it has been tried
  // through on every system.
  const glass = useGlassAvailable();
  return (
    <Page>
      <Section
        title={t("Inspector")}
        footer={t(
          "A pick from the browser extension opens the inspector even when Show after each copy is off.",
        )}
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
        <BrowserRow active={active} t={t} />
      </Section>
      {glass && (
        <Section title={t("Glass")}>
          {glass === "liquid" ? (
            // A Mac lays either of Liquid Glass's two styles, never a mix.
            <Row
              title={t("Liquid glass")}
              subtitle={t(
                "Glass behind the HUD and the Statistics window where they are see-through. Off, they are simply see-through.",
              )}
            >
              <Segments
                label={t("Liquid glass")}
                value={config.clearGlass ? config.glassStyle : "off"}
                options={[
                  ["off", t("Off [glass]")],
                  ["regular", t("Regular [glass]")],
                  ["clear", t("Clear [glass]")],
                ]}
                change={(value) =>
                  update(
                    value === "off"
                      ? { clearGlass: false }
                      : {
                          clearGlass: true,
                          glassStyle: value as "regular" | "clear",
                        },
                  )
                }
              />
            </Row>
          ) : (
            <ToggleRow
              title={t("Frosted glass")}
              subtitle={t(
                "Glass behind the HUD and the Statistics window where they are see-through. Off, they are simply see-through.",
              )}
              checked={config.clearGlass}
              change={(value) => update({ clearGlass: value })}
            />
          )}
          <GlassLabRow t={t} />
        </Section>
      )}
    </Page>
  );
}
