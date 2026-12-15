/* A surface's own look, the resting HUD's or the panel's, as one set of
 * rows: its colours (the system's, light, dark or a colour of its own),
 * glass, transparency and corners; and the panel's background image. Each screen's
 * look starts from All screens'; what a screen sets is its own. */
import type {
  PanelSurface,
  SurfaceAppearance,
  SurfaceGlass,
} from "@agent-hud/protocol";
import { useGlassAvailable } from "../../lib/use-glass-available";
import { useGlassTint } from "../../lib/use-glass-tint";
import { Segments, Slide, SmallButton } from "../SettingsControls";
import { Row } from "../SettingsPrimitives";
import type { DisplayProps } from "./controls";

const SWATCHES = [
  "#1c1c1e",
  "#3a3a3c",
  "#f2f2f7",
  "#24364b",
  "#1e3a2f",
  "#4a2c2a",
  "#0a84ff",
  "#bf5af2",
];
/** The colour a surface starts from when "Custom" is first chosen. */
const FIRST_COLOUR = "#24364b";

type Patch = {
  [K in keyof PanelSurface]?: PanelSurface[K] | null;
};

export function SurfaceRows({
  surface,
  transparency,
  corner,
  change,
  t,
  image = false,
}: {
  /** The look as this screen draws it, All screens' included. */
  surface: PanelSurface;
  /** The transparency it draws with. */
  transparency: number;
  /** The corners it draws with, in points, and the slider's far end. */
  corner: { value: number; max: number };
  change: (patch: Patch) => void;
  t: DisplayProps["t"];
  /** The panel can lay an image behind it; the HUD cannot. */
  image?: boolean;
}) {
  const glass = useGlassAvailable();
  const tint = useGlassTint();
  const appearance: SurfaceAppearance = surface.appearance ?? "system";
  const glassChoice: SurfaceGlass = surface.glass ?? "off";
  const colour = surface.backgroundColor ?? FIRST_COLOUR;
  // Glass that follows the system takes the system's transparency.
  const systemSees = glassChoice === "system" && tint !== null;
  return (
    <>
      <Row title={t("Colour scheme")}>
        <Segments
          label={t("Colour scheme")}
          value={appearance}
          options={[
            ["system", t("System")],
            ["light", t("Light")],
            ["dark", t("Dark")],
            ["custom", t("Custom")],
          ]}
          change={(value) =>
            change(
              value === "custom"
                ? { appearance: "custom", backgroundColor: colour }
                : { appearance: value as SurfaceAppearance },
            )
          }
        />
      </Row>
      {appearance === "custom" && (
        <Row
          title={t("Colour")}
          subtitle={t("Its text turns dark or light as the colour needs.")}
        >
          <div
            role="radiogroup"
            aria-label={t("Colour")}
            className="settings-swatches"
          >
            {SWATCHES.map((value) => (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={colour.toLowerCase() === value}
                aria-label={value}
                title={value}
                className="settings-swatch"
                style={{ background: value }}
                onClick={() => change({ backgroundColor: value })}
              />
            ))}
            <input
              type="color"
              aria-label={t("Other colour")}
              title={t("Other colour")}
              value={colour.slice(0, 7)}
              onChange={(event) =>
                change({ backgroundColor: event.currentTarget.value })
              }
              style={{
                width: 22,
                height: 22,
                padding: 0,
                border: 0,
                background: "none",
                cursor: "pointer",
              }}
            />
          </div>
        </Row>
      )}
      {glass && (
        <Row
          title={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
        >
          <Segments
            label={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
            value={
              glass === "liquid"
                ? glassChoice
                : glassChoice === "system"
                  ? "clear"
                  : glassChoice
            }
            options={[
              ["off", t("Off [glass]")],
              ...(glass === "liquid"
                ? [["system", t("Match system [glass]")] as [string, string]]
                : []),
              ["regular", t("Regular [glass]")],
              ["clear", t("Clear [glass]")],
            ]}
            change={(value) => change({ glass: value as SurfaceGlass })}
          />
        </Row>
      )}
      {!systemSees && (
        <Slide
          title={t("Transparency")}
          value={transparency}
          min={0}
          max={1}
          step={0.05}
          format={(value) => `${Math.round(value * 100)}%`}
          change={(value) => change({ transparency: value })}
        />
      )}
      <Slide
        title={t("Corner radius")}
        value={corner.value}
        min={0}
        max={corner.max}
        step={1}
        format={(value) => `${Math.round(value)} pt`}
        change={(value) => change({ cornerRadius: value })}
      />
      {image && surface.backgroundImage && (
        <Row title={t("Background image")} subtitle={surface.backgroundImage}>
          <SmallButton
            onClick={() =>
              change({
                backgroundImage: null,
                backgroundFit: null,
                backgroundImageOpacity: null,
                backgroundBlur: null,
              })
            }
          >
            {t("Remove")}
          </SmallButton>
        </Row>
      )}
    </>
  );
}
