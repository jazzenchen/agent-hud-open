/* Codex's page: its shared background service, which its command line runs
 * Agent HUD's starts, steering and mode changes through. Shown where Codex
 * has one (macOS, Linux); started only when the person presses Start, with
 * their own Codex. Codex's remote control is never turned here. */
import type { NativeMethod } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { useEffect, useState } from "react";
import { SmallButton } from "../SettingsControls";
import { Notice, Row, Section } from "../SettingsPrimitives";

type Service = {
  available: boolean;
  running: boolean;
  commandLine: string | null;
};

export function CodexService({
  t,
  action,
}: {
  t: Translate;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
}) {
  const [service, setService] = useState<Service | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Looked at again while the page is open: the service can stop, or be
  // started in a terminal, at any time.
  useEffect(() => {
    const read = () =>
      void action("codex_daemon")
        .then((value) => setService(value as Service))
        .catch(() => {});
    read();
    const timer = window.setInterval(read, 5_000);
    return () => window.clearInterval(timer);
  }, []);
  if (!service?.available) return null;
  const start = () => {
    setBusy(true);
    setError(null);
    void action("start_codex_daemon")
      .then((value) => setService(value as Service))
      .catch((reason: unknown) => setError(String(reason)))
      .finally(() => setBusy(false));
  };
  return (
    <Section
      title={t("Codex's background service")}
      footer={t(
        "Codex's command line starts sessions, steers and changes modes through this service. Starting it here leaves Codex's remote control as it is.",
      )}
    >
      <Row
        title={service.running ? t("Running") : t("Not running")}
        subtitle={service.commandLine ?? undefined}
      >
        {!service.running && (
          <SmallButton disabled={busy || !service.commandLine} onClick={start}>
            {t("Start")}
          </SmallButton>
        )}
      </Row>
      {error && <Notice tone="error">{error}</Notice>}
    </Section>
  );
}
