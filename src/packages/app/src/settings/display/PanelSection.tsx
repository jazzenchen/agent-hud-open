/* The panel that opens from the HUD on the selected screen: its density, its
 * sections (each row shows or hides one and moves it up or down; the first
 * three have a small sample under them, and the quota history and the plan
 * value are off until asked for). The agents' quota blocks and their order
 * are in ./QuotaBlocks. */
import { Fragment } from "react";
import type { PanelSurface } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import {
  addedSectionShown,
  isAddedSection,
  withAddedSection,
  type AddedSection,
} from "@agent-hud/hud/panel/added-sections";
import { Row, Section } from "../SettingsPrimitives";
import { Segments, ToggleRow } from "../SettingsControls";
import { PartSample } from "../PartSample";
import type { DisplayProps } from "./controls";
import { ReorderButtons } from "./ReorderButtons";
import { ResetLayoutRow } from "./ResetRows";

const sectionSettings = {
  blocks: { setting: "quotaDetails", sample: "quota" },
  tokens: { setting: "tokenUsage", sample: "tokens" },
  sessions: { setting: "sessionList", sample: "sessions" },
} as const;

type PanelSectionKey = keyof typeof sectionSettings | AddedSection;

const builtIn = (key: string): key is PanelSectionKey =>
  Object.hasOwn(sectionSettings, key) || isAddedSection(key);

export function PanelSection({
  config,
  update,
  t,
  ownPanelSurface,
}: DisplayProps & { ownPanelSurface?: PanelSurface }) {
  const sectionNames: Record<PanelSectionKey, string> = {
    blocks: t("Quota details"),
    tokens: t("Token usage"),
    sessions: t("Session list"),
    quotaHistory: t("Quota history"),
    planValue: t("Plan value"),
  };
  // Saved order first; a section the saved order lacks keeps its default place.
  // A section an agent added to the panel has no row here and keeps its place
  // when the others move.
  const order = [
    ...new Set([...config.panelSections, ...defaultHUDConfig.panelSections]),
  ];
  const sections = order.filter(builtIn);
  const moveSection = (index: number, by: -1 | 1) => {
    const next = [...order],
      from = next.indexOf(sections[index]),
      to = next.indexOf(sections[index + by]);
    [next[from], next[to]] = [next[to], next[from]];
    update({ panelSections: next });
  };

  return (
    <Section title={t("Sections")}>
      <Row title={t("Layout density")}>
        <Segments
          label={t("Layout density")}
          value={config.layoutDensity}
          options={[
            ["comfortable", t("Comfortable")],
            ["normal", t("Normal")],
            ["compact", t("Compact")],
          ]}
          change={(value) =>
            update({ layoutDensity: value as HUDConfig["layoutDensity"] })
          }
        />
      </Row>
      {sections.map((section, index) => {
        const name = sectionNames[section];
        const added = isAddedSection(section);
        const shown = added
          ? addedSectionShown(config.panelLayout, section)
          : config[sectionSettings[section].setting];
        const show = (value: boolean) =>
          isAddedSection(section)
            ? update({
                panelLayout: withAddedSection(
                  config.panelLayout,
                  order,
                  section,
                  value,
                ),
              })
            : update({ [sectionSettings[section].setting]: value });
        return (
          <Fragment key={section}>
            <Row
              title={name}
              below={
                !isAddedSection(section) && (
                  <PartSample
                    kind={sectionSettings[section].sample}
                    enabled={shown}
                    config={config}
                    t={t}
                  />
                )
              }
            >
              <ReorderButtons
                name={name}
                index={index}
                count={sections.length}
                move={(by) => moveSection(index, by)}
                t={t}
              />
              <Switch
                aria-label={name}
                checked={shown}
                onCheckedChange={show}
              />
            </Row>
            {section === "blocks" && (
              <ToggleRow
                title={t("Reset countdown")}
                checked={config.resetCountdown}
                change={(value) => update({ resetCountdown: value })}
                disabled={!config.quotaDetails}
                reason={t("Shown with quota details. Turn those on first.")}
              />
            )}
          </Fragment>
        );
      })}
      <ResetLayoutRow
        config={config}
        update={update}
        t={t}
        ownPanelSurface={ownPanelSurface}
      />
    </Section>
  );
}
