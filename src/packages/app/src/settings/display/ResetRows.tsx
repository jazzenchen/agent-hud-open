/* Back to defaults for the selected screen: the HUD's style and its
 * position, on the HUD page; the panel's layout, on the Panel page. Undo
 * brings back what the last reset replaced, until the page closes or
 * another screen is picked. */
import { useRef, useState } from "react";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import {
  addedSections,
  withAddedSection,
} from "@agent-hud/hud/panel/added-sections";
import { Row } from "../SettingsPrimitives";
import { SmallButton } from "../SettingsControls";
import type { DisplayProps } from "./controls";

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
  "simpleSize",
  "simpleGapScale",
  "ringWidth",
  "simpleStyle",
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

/** What "Panel layout" resets to. */
const layoutDefault = {
  sessionList: true,
  quotaDetails: true,
  resetCountdown: true,
  tokenUsage: true,
  panelWidth: defaultHUDConfig.panelWidth,
  layoutDensity: defaultHUDConfig.layoutDensity,
  panelSections: defaultHUDConfig.panelSections,
  panelOrder: defaultHUDConfig.panelOrder,
};

/** The HUD's style and its position, back to defaults: rows for a card. */
export function ResetStyleRows({
  config,
  update,
  t,
  isAll = false,
  hasHudOverrides = false,
}: DisplayProps & { isAll?: boolean; hasHudOverrides?: boolean }) {
  const previousStyle = useRef<Partial<HUDConfig> | null>(null);
  // The ref doesn't render; this does, so Undo enables and disables.
  const [revision, setRevision] = useState(0);
  const resetStyle = () => {
    previousStyle.current = {
      ...Object.fromEntries(styleKeys.map((key) => [key, config[key]])),
      hudSurface: config.hudSurface,
    };
    update({
      ...Object.fromEntries(
        styleKeys
          .filter(
            (key) =>
              !(
                isAll &&
                (key === "mode" || key === "edge" || key === "offset")
              ),
          )
          .map((key) => [key, defaultHUDConfig[key]]),
      ),
      ...(isAll ? {} : { mode: config.hasNotch ? "notch" : "simple" }),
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
        <Row
          title={t("Reset HUD overrides")}
          subtitle={t("Follow the All screens default HUD style again.")}
        >
          <SmallButton onClick={() => update({ resetHudOverrides: true })}>
            {t("Follow default")}
          </SmallButton>
        </Row>
      )}
      <Row
        title={t("Reset HUD style")}
        subtitle={t("Mode, position, sizes, look and glow.")}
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

/** The panel's layout back to defaults: a row for a card. */
export function ResetLayoutRow({ config, update, t }: DisplayProps) {
  const previousLayout = useRef<Partial<HUDConfig> | null>(null);
  const [revision, setRevision] = useState(0);
  const resetLayout = () => {
    previousLayout.current = {
      sessionList: config.sessionList,
      quotaDetails: config.quotaDetails,
      resetCountdown: config.resetCountdown,
      tokenUsage: config.tokenUsage,
      panelWidth: config.panelWidth,
      layoutDensity: config.layoutDensity,
      panelSections: [...config.panelSections],
      panelOrder: [...config.panelOrder],
      panelLayout: config.panelLayout,
    };
    // The quota history and the plan value are off again, as by default.
    update({
      panelLayout: addedSections.reduce(
        (layout, section) =>
          withAddedSection(layout, config.panelSections, section, false),
        config.panelLayout,
      ),
      ...layoutDefault,
    });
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
  // Whether this screen's panel already matches what the reset goes back to.
  const layoutIsDefault = Object.entries(layoutDefault).every(
    ([key, value]) =>
      JSON.stringify(config[key as keyof typeof layoutDefault]) ===
      JSON.stringify(value),
  );
  return (
    <Row
      title={t("Reset panel layout")}
      tag={layoutIsDefault ? undefined : t("Custom")}
      subtitle={t("Sections, order and density.")}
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
