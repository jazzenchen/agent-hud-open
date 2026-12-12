/* The HUD's transparency sliders, over their whole range; none while Liquid
 * Glass is set to Match system, which takes the system's own Liquid Glass
 * setting instead (getScreenHUDConfig). */
import { useGlassTint } from "../../lib/use-glass-tint";
import { displayControls, type DisplayProps } from "./controls";

export function TransparencyRows({ config, update, t }: DisplayProps) {
  const { slider, percent } = displayControls({ config, update, t });
  const tint = useGlassTint();
  if (config.clearGlass && config.glassFollowsSystem && tint !== null)
    return null;
  return config.mode === "simple" ? (
    <>
      {slider("dockTransparency", t("Dock transparency"), 0, 1, 0.05, percent)}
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
  );
}
