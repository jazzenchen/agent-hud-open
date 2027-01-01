/* Back to defaults for the selected screen: the HUD's style and its
 * position, on the HUD page; the panel's layout and look, on the Panel page.
 * Undo brings back what the last reset replaced, until the page closes or
 * another screen is picked. */
import { useRef, useState } from "react";
import type { PanelSurface } from "@agent-hud/protocol";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import type { HUDConfigPatch } from "../../lib/hud-config-store";
import { Row } from "../SettingsPrimitives";
import { SmallButton } from "../SettingsControls";
import type { DisplayProps } from "./controls";
import { isPanelDefault, panelResetPatch, panelUndoPatch } from "./panel-reset";

/** Everything "HUD style" resets: mode, place, sizes, look and glow. */
const styleKeys = [
  "mode",
  "glowEnabled",
  "glowStyle",
  "glowEffect",
  "breathSeconds",
  "idleBreathSeconds",
  "breathAmplitude",
  "glowRange",
  "glowBlur",
  "glowBrightness",
  "glowOutwardOnly",
  "glowGridPitch",
  "glowGridCore",
  "glowGridFade",
  "glowGridDensity",
  "edge",
  "offset",
  "floatingPosition",
  "simpleSize",
  "simpleGapScale",
  "ringWidth",
  "simpleStyle",
  "segmentDots",
  "hideExhaustedMeters",
  "showsNumbers",
  "greyNumbers",
  "greyNumberOpacity",
  "shortestWindowFirst",
  "separatesAgents",
  "autoHide",
  "restStyle",
  "restBarLength",
  "restBarThickness",
  "restBarColor",
  "dockTransparency",
  "mergesBubbles",
] as const;

/** The HUD's style and its position, back to defaults: rows for a card. */
export function ResetStyleRows({
  config,
  update,
  t,
  isAll = false,
  showsNotchSettings,
  hasHudOverrides = false,
}: DisplayProps & {
  isAll?: boolean;
  showsNotchSettings: boolean;
  hasHudOverrides?: boolean;
}) {
  const previousStyle = useRef<Partial<HUDConfig> | null>(null);
  // The ref doesn't render; this does, so Undo enables and disables.
  const [revision, setRevision] = useState(0);
  const resetStyle = () => {
    const keys = styleKeys.filter((key) => {
      if (key === "mode") return !isAll && config.hasNotch;
      if (key === "edge" || key === "offset" || key === "floatingPosition")
        return !isAll;
      if (key === "mergesBubbles") return showsNotchSettings;
      return true;
    });
    previousStyle.current = {
      ...Object.fromEntries(keys.map((key) => [key, config[key]])),
      hudSurface: config.hudSurface,
    };
    update({
      ...Object.fromEntries(keys.map((key) => [key, defaultHUDConfig[key]])),
      hudSurface: null,
    });
    setRevision(revision + 1);
  };
  const revertStyle = () => {
    if (previousStyle.current) {
      const previous = previousStyle.current;
      previousStyle.current = null;
      update(previous);
      setRevision(revision + 1);
    }
  };
  const resetPosition = () =>
    update({
      edge: "top",
      offset: config.hasNotch && config.mode !== "notch" ? 0 : 0.5,
    });
  return (
    <>
      {!isAll && hasHudOverrides && (
        <Row title={t("This screen has its own HUD settings")}>
          <SmallButton onClick={() => update({ resetHudOverrides: true })}>
            {t("Follow All screens")}
          </SmallButton>
        </Row>
      )}
      <Row
        title={t("Reset HUD style")}
        subtitle={
          config.hasNotch
            ? t("Mode, position, sizes, look and glow.")
            : undefined
        }
      >
        <SmallButton disabled={!previousStyle.current} onClick={revertStyle}>
          {t("Undo")}
        </SmallButton>
        <SmallButton onClick={resetStyle}>{t("Reset")}</SmallButton>
      </Row>
      {!isAll && (
        <Row
          title={t("Reset position")}
          subtitle={t("Back to the top of the screen.")}
        >
          <SmallButton onClick={resetPosition}>{t("Reset")}</SmallButton>
        </Row>
      )}
    </>
  );
}

/** The panel's layout and look back to defaults: a row for a card. */
export function ResetLayoutRow({
  config,
  update,
  t,
  ownPanelSurface,
}: DisplayProps & { ownPanelSurface?: PanelSurface }) {
  const previousLayout = useRef<HUDConfigPatch | null>(null);
  const [revision, setRevision] = useState(0);
  const resetLayout = () => {
    previousLayout.current = panelUndoPatch(config, ownPanelSurface);
    update(panelResetPatch());
    setRevision(revision + 1);
  };
  const revertLayout = () => {
    if (previousLayout.current) {
      const previous = previousLayout.current;
      previousLayout.current = null;
      update(previous);
      setRevision(revision + 1);
    }
  };
  // Whether this scope's panel already matches what the reset goes back to.
  const layoutIsDefault = isPanelDefault(config, ownPanelSurface);
  return (
    <Row
      title={t("Reset panel")}
      tag={layoutIsDefault ? undefined : t("Custom")}
      subtitle={t("Look, background, sections, order, density and blocks.")}
    >
      <SmallButton disabled={!previousLayout.current} onClick={revertLayout}>
        {t("Undo")}
      </SmallButton>
      <SmallButton disabled={layoutIsDefault} onClick={resetLayout}>
        {t("Reset")}
      </SmallButton>
    </Row>
  );
}
