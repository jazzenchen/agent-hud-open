/* Agent HUD's plugin in Claude Code, on Claude's page under Messages: its
 * version in a line, and a button only where something needs doing: install
 * it, bring it up to this release's, or turn it on. Agent HUD never turns on
 * a plugin the person turned off; this button is the one way. */
import { useEffect, useState } from "react";
import type { Translate } from "@agent-hud/ui/format";
import { failure } from "../../lib/agent-plugins";
import {
  nativePlugin,
  type ClaudePluginStatus,
} from "../agent-plugins/services";
import { SmallButton } from "../SettingsControls";
import { Notice, Row, Section } from "../SettingsPrimitives";

export function ClaudePlugin({ t }: { t: Translate }) {
  const [status, setStatus] = useState<ClaudePluginStatus | null>(null);
  const [running, setRunning] = useState(false);
  const [done, setDone] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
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
  }, []);
  if (!status?.found) return null;
  const fix = status.fix ?? null;
  const subtitle = status.version
    ? status.enabled === false
      ? t("Version {{version}}, turned off in Claude Code", {
          version: status.version,
        })
      : fix === "update"
        ? t("Version {{version}}; this release brings {{shipped}}", {
            version: status.version,
            shipped: status.shipped ?? "",
          })
        : fix === "enable"
          ? t("Version {{version}}, not turned on", {
              version: status.version,
            })
          : t("Version {{version}}", { version: status.version })
    : t("Not installed");
  const button =
    fix === "install"
      ? t("Install plugin")
      : fix === "update"
        ? t("Update plugin")
        : fix === "enable"
          ? t("Enable plugin")
          : null;
  const run = async () => {
    if (!fix) return;
    setRunning(true);
    setError(null);
    try {
      setStatus(await nativePlugin(fix));
      setDone(true);
    } catch (failed) {
      setError(failure(t, fix, String(failed)));
    } finally {
      setRunning(false);
    }
  };
  return (
    <>
      {error && <Notice tone="error">{error}</Notice>}
      <Section
        footer={
          done && !error
            ? t(
                "Claude Code sessions already running use it once you run /reload-plugins in them, or start them again.",
              )
            : undefined
        }
      >
        <Row title={t("Agent HUD plugin")} subtitle={subtitle}>
          {button && (
            <SmallButton disabled={running} onClick={() => void run()}>
              {button}
            </SmallButton>
          )}
        </Row>
      </Section>
    </>
  );
}
