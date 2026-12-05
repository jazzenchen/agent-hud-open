/* Settings → Agents → Quota: the agents whose quota or balance Agent HUD
 * reads, a row each with what was read, and the chosen agent's own page:
 * where its reading comes from, how far the reading may go, and its
 * accounts. What of it the panel shows, and in what order, is on the
 * Display page. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { quotaItems } from "../agents/quota-rows";
import { summary } from "../agents/QuotaList";
import { Page } from "../SettingsPrimitives";
import { BrandQuota } from "./BrandQuota";
import { BrandSplit, type BrandListItem } from "./BrandSplit";
import { useBrandRows } from "./use-brand-rows";

export function QuotaPage({
  snapshot,
  action,
  layout,
  open,
}: {
  snapshot: Snapshot;
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  open?: string | null;
}) {
  const t = useT();
  const found = useBrandRows(snapshot, action);
  const read = quotaItems(snapshot, layout);
  // A brand's quota is its account readers' readings; the first reader
  // with something to show stands for the row.
  const rows = (found.rows ?? []).flatMap((row) => {
    const item = read.find((one) => row.quota.includes(one.id));
    return item ? [{ row, item }] : [];
  });
  const items: BrandListItem[] = rows.map(({ row, item }) => {
    const failed = item.unread === "signedOut" || item.unread === "failed";
    return {
      id: row.id,
      name: row.name,
      absent: !row.here && Boolean(item.unread),
      value: summary(snapshot, item),
      dot: failed ? "orange" : item.unread ? "gray" : "green",
      dotLabel: failed
        ? t("Could not be read")
        : item.unread
          ? t("Nothing read yet")
          : t("Ready"),
    };
  });
  return (
    <Page>
      <BrandSplit items={items} first={open}>
        {(id) => {
          const item = rows.find(({ row }) => row.id === id)?.item;
          return item ? (
            <BrandQuota
              key={id}
              t={t}
              snapshot={snapshot}
              action={action}
              item={item}
            />
          ) : null;
        }}
      </BrandSplit>
    </Page>
  );
}
