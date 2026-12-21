import type { Provider, Quota, Snapshot } from "@agent-hud/protocol";
import {
  dateFormat,
  locale,
  localeDateTime,
  snapshotLanguage,
  systemTimeZone,
  type Translate,
} from "@agent-hud/ui/format";
import { usePerform } from "../agents/use-perform";
import { SmallButton } from "../SettingsControls";
import { Notice, Row } from "../SettingsPrimitives";

export function QuotaRefresh({
  t,
  snapshot,
  source,
  quotas,
  hasBalance,
  notice,
  refresh,
}: {
  t: Translate;
  snapshot: Snapshot;
  source: Provider;
  quotas: Quota[];
  hasBalance: boolean;
  notice: string | null;
  refresh: () => Promise<unknown>;
}) {
  const { pending, error, perform } = usePerform();
  const status = source.accountStatus;
  const busy = pending || snapshot.accountsAsking?.includes(source.id);
  // A successful poll can return a cached CLI report. Show when the
  // displayed data was sampled, even when the last attempt failed.
  const at = Math.max(
    ...quotas
      .map((row) => Date.parse(row.observedAt ?? ""))
      .filter(Number.isFinite),
    hasBalance || quotas.some((row) => !row.observedAt)
      ? Date.parse(status?.checkedAt ?? "") || 0
      : 0,
  );
  const time = at
    ? dateFormat(locale(snapshotLanguage(snapshot)), {
        ...localeDateTime,
        timeZone: systemTimeZone(),
      }).format(at)
    : "—";
  const failed = error || status?.transientNotice;
  const message = failed
    ? t("Refresh failed: {{error}}", { error: failed })
    : notice ||
      (status?.status === "error"
        ? t("Could not be read")
        : !quotas.length && !hasBalance
          ? t("No quota or balance read yet")
          : null);
  return (
    <Row
      title={t("Last refreshed")}
      subtitle={<span aria-live="polite">{time}</span>}
      below={
        !busy &&
        message && (
          <Notice
            tone={failed || status?.status === "error" ? "warning" : "info"}
          >
            {message}
          </Notice>
        )
      }
    >
      <SmallButton
        disabled={busy || !source.enabled}
        onClick={() => void perform(refresh)}
      >
        {busy ? t("Refreshing…") : t("Refresh")}
      </SmallButton>
    </Row>
  );
}
