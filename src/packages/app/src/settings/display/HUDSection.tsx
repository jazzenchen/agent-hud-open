/* The resting HUD on the selected screen. Style: a preview, its mode, size,
 * logos and look (glass, transparency), and the resets of the style and the
 * position. Usage: what a Floating HUD's
 * logos say of each agent's usage. */
import { modePatch } from "../../lib/mode-patch";
import type { Snapshot } from "@agent-hud/protocol";
import {
  restsInNotch,
  writesNumbers,
  type HUDConfig,
} from "@agent-hud/hud/model";
import { Row, Section } from "../SettingsPrimitives";
import { Segments } from "../SettingsControls";
import { SmallHUDPreview } from "../SmallHUDPreview";
import { ResetStyleRows } from "./ResetRows";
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
    case "logos":
      return t("The logo alone, with no usage shown.");
  }
}

export function StyleSection({
  snapshot,
  active,
  config,
  update,
  t,
  isAll = false,
  showsNotchSettings,
  hasHudOverrides = false,
}: DisplayProps & {
  snapshot: Snapshot;
  active: boolean;
  isAll?: boolean;
  showsNotchSettings: boolean;
  hasHudOverrides?: boolean;
}) {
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
        ? t(
            "Out of the notch, at its edge. Drop it back on the notch to send it home.",
          )
        : t("Uses this screen's notch.");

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
    <Section title={t("Style")} footer={isAll ? undefined : dragHint}>
      <SmallHUDPreview snapshot={snapshot} config={config} active={active} />
      {!isAll && showsNotchSettings && (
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
      )}
      {showsNotchSettings &&
        (isAll || (config.mode === "notch" && !out) || inNotch) &&
        toggle(
          "mergesBubbles",
          t("Merge bubbles"),
          t(
            "Requests, messages and copies join the notch, which widens to hold them. Off, each stays a bubble beside it.",
          ),
        )}
      {!isAll &&
        config.mode === "notch" &&
        toggle(
          "notchLogos",
          t("Show logos"),
          t(
            "Dragged out of the notch, it shows them inside. In the notch it hides behind the camera and shows none.",
          ),
        )}
      {(isAll ||
        config.mode === "simple" ||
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
      {toggle(
        "botLogos",
        t("Bot logos"),
        t("Agents show as bots while they work."),
      )}
      <ResetStyleRows
        config={config}
        update={update}
        t={t}
        isAll={isAll}
        showsNotchSettings={showsNotchSettings}
        hasHudOverrides={hasHudOverrides}
      />
    </Section>
  );
}

/** What a Floating HUD's logos say of each agent's usage. */
export function UsageSection({
  config,
  update,
  t,
  isAll = false,
}: DisplayProps & { isAll?: boolean }) {
  const { slider, toggle, percent } = displayControls({ config, update, t });
  if (!isAll && config.mode !== "simple") return null;
  return (
    <Section title={t("Usage")}>
      {/* Five choices are wider than a row keeps for its control, in two
          columns or a longer language: they go under the title. */}
      <Row
        title={t("Usage style")}
        subtitle={usageSubtitle(config.simpleStyle, t)}
        below={
          <Segments
            label={t("Usage style")}
            value={config.simpleStyle}
            options={[
              ["rings", t("Rings")],
              ["segments", t("Segments")],
              ["bars", t("Bars")],
              ["numbers", t("Numbers")],
              ["logos", t("Logos only")],
            ]}
            change={(value) =>
              update({ simpleStyle: value as HUDConfig["simpleStyle"] })
            }
          />
        }
      />
      {config.simpleStyle !== "numbers" &&
        config.simpleStyle !== "logos" &&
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
      {config.simpleStyle === "segments" &&
        toggle("segmentDots", t("Dots between segments"))}
      {config.simpleStyle !== "numbers" &&
        config.simpleStyle !== "logos" &&
        toggle(
          "hideExhaustedMeters",
          t("Hide exhausted windows"),
          t(
            "Hide spent rings, segments or bars while another window has quota left. Numbers and alerts stay the same.",
          ),
        )}
      {config.simpleStyle !== "numbers" &&
        config.simpleStyle !== "logos" &&
        toggle(
          "showsNumbers",
          t("Show numbers"),
          t("The most used window's percentage beside each logo."),
        )}
      {writesNumbers(config) && (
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
