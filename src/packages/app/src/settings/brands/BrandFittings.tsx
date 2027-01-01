/* What Agent HUD put into one agent, as a card on its Messages page, next
 * of kin to the capability card: an entry for each thing (hooks, its
 * plugin, HUD tools, the observer), its state as a badge, and a button only
 * where something needs doing. Read from the check at launch, which runs
 * the fix and checks again. */
import { useState } from "react";
import type {
  BrandFitting,
  BrandRow,
  LaunchCheck,
  LaunchFix,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { failure } from "../../lib/agent-plugins";
import { fittingSources } from "./agent-items";
import { SmallButton } from "../SettingsControls";
import { Notice } from "../SettingsPrimitives";

/** Where the card is: the page's top points here. */
export const FITTINGS = "brand-fittings";

type Badge = "ok" | "old" | "off" | "failed" | "cut";

export function fittingName(t: Translate, fitting: string) {
  const names: Record<string, string> = {
    hooks: t("Hooks"),
    plugin: t("Agent HUD plugin"),
    observer: t("Agent HUD observer"),
    tools: t("HUD tools"),
  };
  return names[fitting] ?? fitting;
}

interface Entry {
  source: string;
  name: string | null;
  fitting: BrandFitting;
  badge: Badge;
  /** A line after the badge: versions, or why it could not go in. */
  detail: string | null;
  fix: LaunchFix | null;
}

/** Each thing Agent HUD put into the agent, as the check at launch found it.
 * A thing the check does not look at (an opt-in hook, say) is left out:
 * nothing is known of it, so nothing is said. */
function fittingEntries(row: BrandRow, check: LaunchCheck | null): Entry[] {
  if (!row.here || !check) return [];
  const sources = fittingSources(row);
  return check.rows.flatMap((found): Entry[] => {
    if (!sources.has(found.brand)) return [];
    const engine = row.engines.find((one) => one.source === found.brand);
    const badge: Badge =
      found.state === "older"
        ? "old"
        : found.state === "off"
          ? "off"
          : found.state === "failed"
            ? "failed"
            : found.state === "cut"
              ? "cut"
              : "ok";
    return [
      {
        source: found.brand,
        name: sources.size > 1 ? (engine?.name ?? null) : null,
        fitting: found.fitting,
        badge,
        // Anything not simply in place says why, "cut" included.
        detail: badge === "ok" ? null : found.note,
        fix: found.fix ?? null,
      },
    ];
  });
}

export function BrandFittings({
  t,
  row,
  check,
  fix: setRight,
}: {
  t: Translate;
  row: BrandRow;
  check: LaunchCheck | null;
  /** Sets one thing right; answers what running sessions need now. */
  fix: (
    brand: string,
    fitting: BrandFitting,
    what: LaunchFix,
  ) => Promise<string | null>;
}) {
  const [running, setRunning] = useState(false);
  const [after, setAfter] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const entries = fittingEntries(row, check);
  // All in place: a line in the capability card says so (BrandFittingsLine);
  // still being checked: nothing yet, so the page does not jump.
  if (entries.every((entry) => entry.badge === "ok")) return null;
  const badges: Record<Badge, string> = {
    ok: t("In place"),
    old: t("Older version"),
    off: t("Turned off"),
    failed: t("Could not be added"),
    cut: t("Not usable now"),
  };
  const buttons: Record<LaunchFix, string> = {
    install: t("Install"),
    update: t("Update"),
    enable: t("Enable"),
  };
  const run = async (
    source: string,
    fitting: BrandFitting,
    what: LaunchFix,
  ) => {
    setRunning(true);
    setError(null);
    try {
      setAfter(await setRight(source, fitting, what));
    } catch (failed) {
      setError(failure(t, what, String(failed)));
    } finally {
      setRunning(false);
    }
  };
  return (
    <section className="settings-section" data-guide={FITTINGS}>
      <header className="settings-section-header">
        <div>
          <h2>{t("Agent HUD components")}</h2>
        </div>
      </header>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="settings-card brand-abilities">
        {entries.map(({ source, name, fitting, badge, detail, fix }) => (
          <div key={`${source}:${fitting}`} className="brand-fitting">
            <span className="brand-fitting-name">
              {name && `${name} · `}
              {fittingName(t, fitting)}
            </span>
            <span className={`brand-badge is-${badge}`}>{badges[badge]}</span>
            {detail && <span className="brand-fitting-detail">{detail}</span>}
            {fix && (
              <SmallButton
                disabled={running}
                onClick={() => void run(source, fitting, fix)}
              >
                {buttons[fix]}
              </SmallButton>
            )}
          </div>
        ))}
      </div>
      {after && !error && <div className="settings-footnote">{after}</div>}
    </section>
  );
}

/** While everything Agent HUD added is in place: one line for the
 * capability card, its things named, instead of a card of their own. */
export function BrandFittingsLine({
  t,
  row,
  check,
}: {
  t: Translate;
  row: BrandRow;
  check: LaunchCheck | null;
}) {
  const entries = fittingEntries(row, check);
  if (!entries.length || entries.some((entry) => entry.badge !== "ok"))
    return null;
  return (
    <div className="brand-can-line">
      <span className="brand-can-label">{t("Installed")}</span>
      <span className="brand-cans">
        {[...new Set(entries.map(({ fitting }) => fitting))].map((fitting) => (
          <span key={fitting} className="brand-can is-go">
            {fittingName(t, fitting)}
          </span>
        ))}
      </span>
    </div>
  );
}
