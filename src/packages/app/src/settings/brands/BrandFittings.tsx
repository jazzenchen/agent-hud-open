/* What Agent HUD put into one agent, as a card on its Messages page, next
 * of kin to the capability card: an entry for each thing (hooks, its
 * plugin, HUD tools, the observer), its state as a badge, and a button only
 * where something needs doing. Read from the check at launch and, for
 * Claude Code's plugin, from the plugin's own status, until every brand
 * says each thing's state itself. */
import { useEffect, useState } from "react";
import type { BrandFitting, BrandRow, LaunchCheck } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { failure } from "../../lib/agent-plugins";
import {
  nativePlugin,
  type ClaudePluginStatus,
} from "../agent-plugins/services";
import { SmallButton } from "../SettingsControls";
import { Notice } from "../SettingsPrimitives";

/** Where the card is: the page's top points here. */
export const FITTINGS = "brand-fittings";

type Badge = "ok" | "missing" | "old" | "off" | "failed" | "checking";
type Fix = "install" | "update" | "enable";

export function fittingName(t: Translate, fitting: string) {
  const names: Record<string, string> = {
    hooks: t("Hooks"),
    plugin: t("Agent HUD plugin"),
    observer: t("Agent HUD observer"),
    tools: t("HUD tools"),
  };
  return names[fitting] ?? fitting;
}

/** Claude Code's plugin: its status, read when the page opens and when the
 * window comes back, and the one thing that sets it right. */
function useClaudePlugin(on: boolean) {
  const [status, setStatus] = useState<ClaudePluginStatus | null>(null);
  useEffect(() => {
    if (!on) return;
    let dead = false;
    const read = () =>
      void nativePlugin("status")
        .then((next) => {
          if (!dead) setStatus(next);
        })
        .catch(() => undefined);
    read();
    window.addEventListener("focus", read);
    return () => {
      dead = true;
      window.removeEventListener("focus", read);
    };
  }, [on]);
  return [status, setStatus] as const;
}

interface Entry {
  fitting: BrandFitting;
  badge: Badge;
  /** A line after the badge: versions, or why it could not go in. */
  detail: string | null;
  fix: Fix | null;
}

export function BrandFittings({
  t,
  row,
  check,
}: {
  t: Translate;
  row: BrandRow;
  check: LaunchCheck | null;
}) {
  const claude = row.id === "claude" && row.here;
  const [plugin, setPlugin] = useClaudePlugin(claude);
  const [running, setRunning] = useState(false);
  const [done, setDone] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!row.here || row.fittings.length === 0) return null;
  const entries: Entry[] = row.fittings.map((fitting) => {
    if (fitting === "plugin" && claude && plugin?.found) {
      const fix = plugin.fix ?? null;
      const versions = t("{{version}} installed; this build has {{shipped}}", {
        version: plugin.version ?? "",
        shipped: plugin.shipped ?? "",
      });
      return {
        fitting,
        fix,
        badge: !plugin.version
          ? "missing"
          : fix === "update"
            ? "old"
            : fix === "enable" || plugin.enabled === false
              ? "off"
              : "ok",
        detail:
          fix === "update"
            ? versions
            : plugin.version
              ? t("Version {{version}}", { version: plugin.version })
              : null,
      };
    }
    const found = check?.rows.find(
      (one) => one.brand === row.id && one.fitting === fitting,
    );
    if (!check) return { fitting, badge: "checking", detail: null, fix: null };
    if (!found) return { fitting, badge: "missing", detail: null, fix: null };
    return found.state === "failed"
      ? { fitting, badge: "failed", detail: found.note, fix: null }
      : { fitting, badge: "ok", detail: null, fix: null };
  });
  const badges: Record<Badge, string> = {
    ok: t("In place"),
    missing: t("Missing"),
    old: t("Older version"),
    off: t("Turned off"),
    failed: t("Could not be added"),
    checking: t("Checking…"),
  };
  const buttons: Record<Fix, string> = {
    install: t("Install"),
    update: t("Update"),
    enable: t("Enable"),
  };
  const run = async (fix: Fix) => {
    setRunning(true);
    setError(null);
    try {
      setPlugin(await nativePlugin(fix));
      setDone(true);
    } catch (failed) {
      setError(failure(t, fix, String(failed)));
    } finally {
      setRunning(false);
    }
  };
  return (
    <section className="settings-section" data-guide={FITTINGS}>
      <header className="settings-section-header">
        <div>
          <h2>{t("What Agent HUD added")}</h2>
        </div>
      </header>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="settings-card brand-abilities">
        {entries.map(({ fitting, badge, detail, fix }) => (
          <div key={fitting} className="brand-fitting">
            <span className="brand-fitting-name">
              {fittingName(t, fitting)}
            </span>
            <span className={`brand-badge is-${badge}`}>{badges[badge]}</span>
            {detail && <span className="brand-fitting-detail">{detail}</span>}
            {fix && (
              <SmallButton disabled={running} onClick={() => void run(fix)}>
                {buttons[fix]}
              </SmallButton>
            )}
          </div>
        ))}
      </div>
      {done && !error && (
        <div className="settings-footnote">
          {t(
            "Claude Code sessions already running use it once you run /reload-plugins in them, or start them again.",
          )}
        </div>
      )}
    </section>
  );
}
