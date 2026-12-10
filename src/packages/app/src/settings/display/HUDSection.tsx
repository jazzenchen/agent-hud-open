/* The resting HUD on the selected screen. Style: a preview, its mode, size
 * and look (appearance, glass, transparency). Usage: what a Floating HUD's
 * logos say of each agent's usage. */
import { modePatch } from "../../lib/mode-patch";
import type { Snapshot } from "@agent-hud/protocol";
import { restsInNotch, type HUDConfig } from "@agent-hud/hud/model";
import { Row, Section } from "../SettingsPrimitives";
import { Segments } from "../SettingsControls";
import { SmallHUDPreview } from "../SmallHUDPreview";
import { GlassRow } from "./GlassRow";
import { TransparencyRows } from "./TransparencyRows";
import { displayControls, type DisplayProps } from "./controls";

/** What a Simple mark draws, in a sentence. */
function usageSubtitle(
  style: HUDConfig["simpleStyle"],
  t: DisplayProps["t"],
): string {
  switch (style) {
    case "rings":
      return t("One ring per window round the logo, the first outermost.");
    case "segments":
      return t("One ring round the logo, split into a segment per window.");
    case "bars":
      return t("One bar per window beside the logo, the first on top.");
    case "numbers":
      return t("The most used window's percentage beside the logo.");
  }
}

export function StyleSection({
  snapshot,
  active,
  config,
  update,
  t,
}: DisplayProps & { snapshot: Snapshot; active: boolean }) {
  const { slider, toggle, pt } = displayControls({
    config,
    update,
    t,
  });

  // A Simple dock dropped on the notch rests there and draws as the notch,
  // until it is dragged out: the mode stays the one chosen here. A Notch
  // dragged out keeps its look at its edge, with its logos.
  const inNotch = config.mode === "simple" && restsInNotch(config);
  const out = config.mode === "notch" && config.notchOut;
  const modeSubtitle =
    config.mode === "simple"
      ? inNotch
        ? t(
            "Resting in the notch, so it draws as the notch. Drag it out and it floats again.",
          )
        : t("A small dock you can drag to any edge.")
      : out
        ? config.hasNotch
          ? t(
              "Out of the notch, at its edge. Drop it back on the notch to send it home.",
            )
          : t(
              "Out of its place, at its edge. Drop it back at the top centre to send it home.",
            )
        : config.hasNotch
          ? t("Uses this screen's notch.")
          : t("No notch here, so it draws a stand-in bar.");

  const dragHint =
    config.mode === "notch"
      ? t(
          "Drag the notch to any edge to take it out: it keeps the notch's look.",
        )
      : config.hasNotch
        ? t(
            "Drag the HUD on screen to move it. Dropped on the notch, it draws as the notch until you drag it out.",
          )
        : t("Drag the HUD on screen to move it.");

  return (
    <Section title={t("Style")} footer={dragHint}>
      <SmallHUDPreview snapshot={snapshot} config={config} active={active} />
      <Row anchor="hud-mode" title={t("Mode")} subtitle={modeSubtitle}>
        <Segments
          label={t("Mode")}
          value={config.mode}
          options={[
            ["notch", t("Notch")],
            ["simple", t("Floating")],
          ]}
          change={(value) =>
            update(modePatch(config, value as HUDConfig["mode"]))
          }
        />
      </Row>
      {((config.mode === "notch" && !out) || inNotch) &&
        toggle(
          "mergesBubbles",
          t("Merge bubbles"),
          t(
            "Requests, messages and copies join the notch, which widens to hold them. Off, each stays a bubble beside it.",
          ),
        )}
      {config.mode === "notch" &&
        toggle(
          "notchLogos",
          t("Show logos"),
          t(
            "Dragged out of the notch, it shows them inside. In the notch it hides behind the camera and shows none.",
          ),
        )}
      {(config.mode === "simple" ||
        (config.mode === "notch" && config.notchLogos)) && (
        <>
          {slider("simpleSize", t("Size"), 12, 60, 1, pt)}
          {slider(
            "simpleGapScale",
            t("Logo spacing"),
            0.1,
            0.6,
            0.05,
            (value) => pt(value * config.simpleSize),
          )}
        </>
      )}
      <Row
        title={t("Appearance")}
        subtitle={
          config.hasNotch && config.mode === "notch"
            ? t("The notch stays black; its panel uses this.")
            : undefined
        }
      >
        <Segments
          label={t("HUD appearance")}
          value={config.appearance}
          options={[
            ["system", t("System")],
            ["light", t("Light")],
            ["dark", t("Dark")],
          ]}
          change={(value) =>
            update({ appearance: value as HUDConfig["appearance"] })
          }
        />
      </Row>
      <GlassRow config={config} update={update} t={t} />
      <TransparencyRows config={config} update={update} t={t} />
    </Section>
  );
}

/** What a Floating HUD's logos say of each agent's usage. */
export function UsageSection({ config, update, t }: DisplayProps) {
  const { slider, toggle, percent } = displayControls({ config, update, t });
  if (config.mode !== "simple") return null;
  return (
    <Section title={t("Usage")}>
      <Row
        title={t("Usage style")}
        subtitle={usageSubtitle(config.simpleStyle, t)}
      >
        <Segments
          label={t("Usage style")}
          value={config.simpleStyle}
          options={[
            ["rings", t("Rings")],
            ["segments", t("Segments")],
            ["bars", t("Bars")],
            ["numbers", t("Numbers")],
          ]}
          change={(value) =>
            update({ simpleStyle: value as HUDConfig["simpleStyle"] })
          }
        />
      </Row>
      {config.simpleStyle !== "numbers" &&
        slider(
          "ringWidth",
          config.simpleStyle === "bars"
            ? t("Bar thickness")
            : t("Ring thickness"),
          1,
          4,
          0.5,
          (value) =>
            `${(config.simpleStyle === "bars" ? value + 0.5 : value).toFixed(1)} pt`,
        )}
      {config.simpleStyle !== "numbers" &&
        toggle(
          "showsNumbers",
          t("Show numbers"),
          t("The most used window's percentage beside each logo."),
        )}
      {(config.simpleStyle === "numbers" || config.showsNumbers) && (
        <>
          {toggle("greyNumbers", t("Grey numbers"))}
          {config.greyNumbers &&
            slider(
              "greyNumberOpacity",
              t("Number opacity"),
              0.25,
              1,
              0.05,
              percent,
            )}
          {toggle(
            "shortestWindowFirst",
            t("Shortest window first"),
            t("The shortest window's percentage beside each logo."),
          )}
        </>
      )}
      {toggle(
        "separatesAgents",
        t("Separate agents"),
        t("Hovering a logo opens only its agent."),
      )}
    </Section>
  );
}
