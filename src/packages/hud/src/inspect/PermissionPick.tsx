/* A new session's permission mode, under the place it starts in: the
 * agent's own modes by its own names, its default chosen first; a mode that
 * never asks comes last, is never chosen for the person, and says so. Shown
 * only where the start takes a mode. */
import type { InspectTarget, InspectTargets } from "@agent-hud/protocol";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertInk } from "../tokens";
import { levelOf, levelsOf } from "./permission-levels";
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
  if (target?.kind !== "new") return null;
  const levels = levelsOf(targets, target.client);
  if (!levels.length) return null;
  const level = levelOf(target, levels);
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
            choose({ ...target, permission: event.target.value })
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
