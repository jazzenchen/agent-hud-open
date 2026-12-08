/* A session's permission mode, under the place a message goes to: a new
 * session's, its agent's default chosen first; a running one's where its
 * agent lets a message change it, its mode now chosen first. The agent's
 * own modes, named as the web page names them; a mode that never asks comes
 * last, is never chosen for the person, and says so. Shown only where there
 * is a mode to choose. */
import type { InspectTarget, InspectTargets } from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertInk } from "../tokens";
import { chosenLevel, levelsFor, pick } from "./permission-levels";
import { permissionName } from "./permission-names";

export function PermissionPick({
  target,
  targets,
  choose,
  light,
}: {
  target: InspectTarget | null;
  targets: InspectTargets | null;
  choose: (next: InspectTarget) => void;
  light: boolean;
}) {
  const t = useT();
  const { language } = useFormat();
  const ground = useGround(light);
  if (!target) return null;
  const levels = levelsFor(targets, target);
  if (!levels.length) return null;
  // A session whose mode is not known keeps it until one is picked.
  const level = chosenLevel(targets, target);
  const label = t("Permission mode");
  return (
    <div style={{ ...cardColumn(3), padding: "0 8px" }}>
      <label
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          fontSize: 11,
          color: alertInk(0.55, ground),
        }}
      >
        <span style={{ flex: 1 }}>{label}</span>
        <select
          aria-label={label}
          value={level?.id ?? ""}
          onChange={(event) =>
            choose(pick(targets, target, event.target.value))
          }
          style={{
            maxWidth: 230,
            padding: "2px 4px",
            border: 0,
            borderRadius: 6,
            background: light ? "rgba(0,0,0,0.05)" : "rgba(255,255,255,0.08)",
            color: "inherit",
            fontSize: 11.5,
          }}
        >
          {!level && <option value="">{t("Keep as it is")}</option>}
          {levels.map((one) => (
            <option key={one.id} value={one.id}>
              {one.neverAsks
                ? t("{{mode}} (never asks)", {
                    mode: permissionName(language, target.client, one),
                  })
                : permissionName(language, target.client, one)}
            </option>
          ))}
        </select>
      </label>
      {level?.neverAsks && (
        <span style={{ fontSize: 10.5, color: alertInk(0.5, ground) }}>
          {t("Never asks: it runs every command and edit on its own.")}
        </span>
      )}
    </div>
  );
}
