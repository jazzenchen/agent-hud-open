/* The glass behind the Statistics window: Liquid Glass on a Mac (Off,
 * Match system, Regular, Clear), Acrylic on Windows (Off, Regular, Clear);
 * none where the system has no glass. The HUD and the panel have their own
 * (SurfaceRows). */
import { Row } from "../SettingsPrimitives";
import { Segments } from "../SettingsControls";
import { useGlassAvailable } from "../../lib/use-glass-available";
import type { DisplayProps } from "./controls";

export function GlassRow({ config, update, t }: DisplayProps) {
  const glass = useGlassAvailable();
  if (!glass) return null;
  return (
    <Row
      title={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
      subtitle={
        glass === "liquid"
          ? t(
              "Behind the Statistics window where it is see-through. Match system follows System Settings → Appearance → Liquid Glass.",
            )
          : t("Behind the Statistics window where it is see-through.")
      }
    >
      <Segments
        label={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
        value={
          !config.clearGlass
            ? "off"
            : glass === "liquid" && config.glassFollowsSystem
              ? "system"
              : config.glassStyle
        }
        options={[
          ["off", t("Off [glass]")],
          ...(glass === "liquid"
            ? [["system", t("Match system [glass]")] as [string, string]]
            : []),
          ["regular", t("Regular [glass]")],
          ["clear", t("Clear [glass]")],
        ]}
        change={(value) =>
          update(
            value === "off"
              ? { clearGlass: false }
              : value === "system"
                ? { clearGlass: true, glassFollowsSystem: true }
                : {
                    clearGlass: true,
                    glassFollowsSystem: false,
                    glassStyle: value as "regular" | "clear",
                  },
          )
        }
      />
    </Row>
  );
}
