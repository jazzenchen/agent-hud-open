/* A feature the client could have and Agent HUD has closed
 * (`ClientRow.closedFeatures`). Its switch stays off; a click says why, and
 * where it can be turned on. */
import { useState } from "react";
import { ToggleRow } from "../SettingsControls";
import { Footnote } from "../SettingsPrimitives";

export function ClosedFeature({
  title,
  reason,
}: {
  title: string;
  reason?: string;
}) {
  const [shown, setShown] = useState(false);
  if (!reason) return null;
  return (
    <ToggleRow
      title={title}
      checked={false}
      change={() => setShown(true)}
      below={
        shown ? (
          <div role="status">
            <Footnote>{reason}</Footnote>
          </div>
        ) : undefined
      }
    />
  );
}
