/* Resting Floating HUD surface controls: appearance, transparency, per-surface
 * glass override and custom backdrop clear. Notch stays hardware black when
 * docked, so custom HUD surface settings apply only to Floating mode. */
import type { SurfaceAppearance } from "@agent-hud/protocol";
import { resolveSurfaceGlass } from "@agent-hud/hud/PanelBackdrop";
import { dockTransparency } from "@agent-hud/hud/hud-ground";
import { useGlassAvailable } from "../../lib/use-glass-available";
import { useGlassTint } from "../../lib/use-glass-tint";
import { Segments, Slide, SmallButton } from "../SettingsControls";
import { Row } from "../SettingsPrimitives";
import type { DisplayProps } from "./controls";

export function TransparencyRows({
  config,
  update,
  t,
  isAll = false,
}: DisplayProps & { isAll?: boolean }) {
  const glass = useGlassAvailable();
  const tint = useGlassTint();
  if (!isAll && config.mode !== "simple") return null;

  const surface = config.hudSurface ?? {};
  const appearance = surface.appearance ?? "inherit";
  // On All screens, Follow app clears the default. On one screen it is kept
  // as the screen's own choice: clearing it there would follow All screens,
  // which may name Light or Dark.
  const followApp = isAll ? null : ("inherit" as const);
  const glassChoice =
    surface.clearGlass === true
      ? "on"
      : surface.clearGlass === false
        ? "off"
        : "inherit";
  const effectiveGlass = resolveSurfaceGlass(
    surface.clearGlass,
    config.clearGlass,
  );
  const systemControlsGlass =
    effectiveGlass && config.glassFollowsSystem && tint !== null;
  const see = dockTransparency(config);
  const customDesc = [
    surface.backgroundColor,
    surface.borderColor ? `Border ${surface.borderColor}` : undefined,
    surface.backgroundImage ? t("Custom image") : undefined,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <>
      <Row
        title={t("HUD appearance")}
        subtitle={t(
          "Independent from the app and the panel on this screen (Floating HUD only).",
        )}
      >
        <Segments
          label={t("HUD appearance")}
          value={appearance}
          options={[
            ["inherit", t("Follow app")],
            ["light", t("Light")],
            ["dark", t("Dark")],
          ]}
          change={(value) =>
            update({
              hudSurface: {
                appearance:
                  value === "inherit"
                    ? followApp
                    : (value as SurfaceAppearance),
              },
            })
          }
        />
      </Row>
      {!systemControlsGlass && (
        <Slide
          title={t("HUD transparency")}
          value={see}
          min={0}
          max={1}
          step={0.05}
          format={(value) => `${Math.round(value * 100)}%`}
          change={(value) => update({ hudSurface: { transparency: value } })}
        />
      )}
      {glass && (
        <Row
          title={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
          subtitle={t(
            "Override the app glass setting just for the Floating HUD.",
          )}
        >
          <Segments
            label={t("HUD glass")}
            value={glassChoice}
            options={[
              ["inherit", t("Follow app")],
              ["on", t("On")],
              ["off", t("Off [glass]")],
            ]}
            change={(value) =>
              update({
                hudSurface: {
                  clearGlass: value === "inherit" ? followApp : value === "on",
                },
              })
            }
          />
        </Row>
      )}
      {customDesc && (
        <Row title={t("Custom HUD backdrop")} subtitle={customDesc}>
          <SmallButton
            onClick={() =>
              update({
                hudSurface: {
                  backgroundColor: null,
                  borderColor: null,
                  backgroundImage: null,
                  backgroundFit: null,
                  backgroundImageOpacity: null,
                  backgroundBlur: null,
                },
              })
            }
          >
            {t("Clear")}
          </SmallButton>
        </Row>
      )}
    </>
  );
}
