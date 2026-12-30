/* The look of the hover panel and of the resting HUD, each its own: on All
 * screens for every screen, or on one screen for that screen alone. */
import {
  CORNER_RADIUS_MAX,
  dockCornerRadius,
  panelCornerRadius,
} from "@agent-hud/hud/geometry";
import { panelTransparency } from "@agent-hud/hud/hud-ground";
import { SmallButton } from "../SettingsControls";
import { Row, Section } from "../SettingsPrimitives";
import type { DisplayProps } from "./controls";
import { SurfaceRows } from "./SurfaceRows";

/** The panel slider's far end, unless a look's own (from an agent) is
 * rounder. */
const PANEL_CORNER_SLIDER = 40;

export function PanelSurfaceSection({
  config,
  update,
  t,
  isAll,
  hasOverride,
}: DisplayProps & { isAll: boolean; hasOverride: boolean }) {
  return (
    <Section title={t("Panel appearance")}>
      <SurfaceRows
        surface={config.panelSurface ?? {}}
        transparency={panelTransparency(config)}
        corner={{
          value: panelCornerRadius(config),
          max: Math.max(PANEL_CORNER_SLIDER, panelCornerRadius(config)),
        }}
        change={(patch) => update({ panelSurface: patch })}
        t={t}
        image
      />
      {!isAll && hasOverride && (
        <Row title={t("This screen has its own look")}>
          <SmallButton onClick={() => update({ panelSurface: null })}>
            {t("Follow All screens")}
          </SmallButton>
        </Row>
      )}
    </Section>
  );
}

/** The resting HUD's: the Floating dock, and a notch dragged out of the
 * notch (at the notch it stays black). */
export function HUDSurfaceSection({
  config,
  update,
  t,
  showsNotchSettings,
}: DisplayProps & { showsNotchSettings: boolean }) {
  return (
    <Section
      title={t("HUD appearance")}
      footer={
        showsNotchSettings &&
        t(
          "At the camera notch the notch stays black; dragged out, it takes this look.",
        )
      }
    >
      <SurfaceRows
        surface={config.hudSurface ?? {}}
        transparency={
          config.hudSurface?.transparency ?? config.dockTransparency
        }
        corner={{
          value: dockCornerRadius(config),
          // Its far end is the corners its Size gives it, fully round or
          // near it; a look's own past that (from an agent) widens it.
          max: Math.min(
            CORNER_RADIUS_MAX,
            Math.max(
              dockCornerRadius({ simpleSize: config.simpleSize }),
              dockCornerRadius(config),
            ),
          ),
        }}
        change={(patch) => update({ hudSurface: patch })}
        t={t}
      />
    </Section>
  );
}
