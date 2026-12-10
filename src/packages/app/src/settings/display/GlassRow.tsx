/* The glass behind the HUD and the Statistics window, for every screen:
 * Liquid Glass on a Mac (Off, Match system, Regular, Clear), Acrylic on
 * Windows (Off, Regular, Clear); none where the system has no glass. */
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
              "Glass behind the HUD and the Statistics window where they are see-through. Match system follows System Settings → Appearance → Liquid Glass. Off, they are simply see-through.",
            )
          : t(
              "Glass behind the HUD and the Statistics window where they are see-through. Off, they are simply see-through.",
            )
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
