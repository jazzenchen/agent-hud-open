/* The General page's colour-blind mode: colours that do not tell levels apart
 * by hue alone. */
import { useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { Segments } from "./SettingsControls";
import { Notice, Row } from "./SettingsPrimitives";
import type { SettingsPaneProps } from "./SettingsPrimitives";

export function ColorblindRow({
  snapshot,
  action,
}: Pick<SettingsPaneProps, "snapshot" | "action">) {
  const t = useT();
  const [problem, setProblem] = useState("");
  return (
    <>
      <Row title={t("Colour-blind mode")}>
        <Segments
          label={t("Colour-blind mode")}
          value={snapshot.settings.colorblindMode ?? "off"}
          options={[
            ["off", t("Off")],
            ["on", t("On")],
          ]}
          change={(value) => {
            setProblem("");
            void action("set_setting", { key: "colorblindMode", value }).catch(
              () => setProblem(t("This setting could not be saved.")),
            );
          }}
        />
      </Row>
      {problem ? <Notice tone="error">{problem}</Notice> : null}
    </>
  );
}
