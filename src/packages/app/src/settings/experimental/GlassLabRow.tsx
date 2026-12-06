// The window lab, on Experimental: a window for trying the system's glass
// behind a page (its kind, light or dark, tint and transparency) live, where
// the system has glass to try.
import { invoke } from "@tauri-apps/api/core";
import type { Translate } from "@agent-hud/ui/format";
import { useGlassAvailable } from "../../lib/use-glass-available";
import { LinkButton } from "../SettingsControls";
import { Row } from "../SettingsPrimitives";

export function GlassLabRow({ t }: { t: Translate }) {
  const glass = useGlassAvailable();
  if (!glass) return null;
  return (
    <Row
      title={t("Window lab")}
      subtitle={t(
        "Try the system's glass behind a window, its kind, tint and transparency, and see what changes.",
      )}
    >
      <LinkButton
        onClick={() =>
          void invoke("open_glass_lab").catch((error) =>
            console.warn("The window lab could not open", error),
          )
        }
      >
        {t("Open")}
      </LinkButton>
    </Row>
  );
}
