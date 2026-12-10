/* The HUD's transparency: with Liquid Glass on where the system keeps a
 * Liquid Glass slider of its own, a switch that follows it; else, or with the
 * switch off, the sliders. Over Liquid Glass the sliders span the glass's own
 * range (glassLook), from fully tinted to clearest, as the system's does. */
import { ToggleRow } from "../SettingsControls";
import { useGlassTint } from "../../lib/use-glass-tint";
import { displayControls, type DisplayProps } from "./controls";

export function TransparencyRows({ config, update, t }: DisplayProps) {
  const { slider, percent } = displayControls({ config, update, t });
  const tint = useGlassTint();
  const offered = config.clearGlass && tint !== null;
  const follows = offered && config.glassFollowsSystem;
  return (
    <>
      {offered && (
        <ToggleRow
          title={t("Match system transparency")}
          subtitle={t(
            "Liquid Glass as see-through as in System Settings → Appearance.",
          )}
          checked={config.glassFollowsSystem}
          change={(value) =>
            // Off, the sliders start where the system's glass was, so the
            // HUD does not jump.
            update(
              value
                ? { glassFollowsSystem: true }
                : {
                    glassFollowsSystem: false,
                    solidTransparency: config.solidTransparency,
                    dockTransparency: config.dockTransparency,
                  },
            )
          }
        />
      )}
      {!follows &&
        (config.mode === "simple" ? (
          <>
            {slider(
              "dockTransparency",
              t("Dock transparency"),
              0,
              1,
              0.05,
              percent,
            )}
            {slider(
              "solidTransparency",
              t("Panel and window transparency"),
              0,
              1,
              0.05,
              percent,
            )}
          </>
        ) : (
          slider("solidTransparency", t("Transparency"), 0, 1, 0.05, percent)
        ))}
    </>
  );
}
