/* Settings → Agents → Quota: the agents whose quota or balance Agent HUD
 * reads, a row each with what was read, and the chosen agent's own page:
 * where its reading comes from, how far the reading may go, and its
 * accounts. What of it the panel shows, and in what order, is on the
 * Display page. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { quotaItems } from "../agents/quota-rows";
import { summary } from "../agents/QuotaList";
import { Notice, Page } from "../SettingsPrimitives";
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
  // An agent that is not on this computer and was never read is listed all
  // the same, under "Not installed", as on the Messages page.
  const away = (found.rows ?? []).filter(
    (row) =>
      !row.here &&
      row.quota.length > 0 &&
      !rows.some((one) => one.row.id === row.id),
  );
  const present: BrandListItem[] = rows.map(({ row, item }) => {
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
  // In the order of the Messages page's list.
  const place = (id: string) =>
    (found.rows ?? []).findIndex((row) => row.id === id);
  const items: BrandListItem[] = [
    ...present,
    ...away.map((row) => ({
      id: row.id,
      name: row.name,
      absent: true,
      dot: "gray" as const,
      dotLabel: t("Not installed"),
    })),
  ].sort((one, other) => place(one.id) - place(other.id));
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
          ) : (
            <Notice>
              {t(
                "Not on this computer, so there is nothing of it to read yet.",
              )}
            </Notice>
          );
        }}
      </BrandSplit>
    </Page>
  );
}
