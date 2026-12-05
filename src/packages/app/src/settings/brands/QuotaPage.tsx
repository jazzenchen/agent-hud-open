/* Settings → Agents → Quota: the agents whose quota or balance Agent HUD
 * reads, a row each with whether the HUD shows it, and the chosen agent's
 * own page: where its reading comes from, its accounts and windows, and
 * how it is read. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { quotaItems } from "../agents/quota-rows";
import { QuotaExpanded } from "../agents/QuotaList";
import { usePerform } from "../agents/use-perform";
import { Page } from "../SettingsPrimitives";
import { BrandSplit, type BrandListItem } from "./BrandSplit";
import { useBrandRows } from "./use-brand-rows";

export function QuotaPage({
  snapshot,
  active,
  action,
  layout,
  onLayout,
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
  const { pending, perform } = usePerform();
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
      on: item.block ? item.shown : undefined,
      dot: failed ? "orange" : item.unread ? "gray" : "green",
      dotLabel: failed
        ? t("Could not be read")
        : item.unread
          ? t("Nothing read yet")
          : t("Ready"),
    };
  });
  const toggle = (chosen: BrandListItem, value: boolean) => {
    const block = rows.find(({ row }) => row.id === chosen.id)?.item.block;
    if (!block) return;
    void perform(() =>
      onLayout({
        ...layout,
        blocks: {
          ...layout.blocks,
          [block]: { ...(layout.blocks?.[block] ?? {}), hidden: !value },
        },
      }),
    );
  };
  return (
    <Page>
      <BrandSplit
        items={items}
        first={open}
        pending={pending}
        toggle={toggle}
        switchLabel={(item) =>
          t("Show {{agent}} on the HUD", { agent: item.name })
        }
      >
        {(id) => {
          const item = rows.find(({ row }) => row.id === id)?.item;
          return item ? (
            <QuotaExpanded
              key={id}
              t={t}
              snapshot={snapshot}
              active={active}
              action={action}
              layout={layout}
              onLayout={onLayout}
              item={item}
            />
          ) : null;
        }}
      </BrandSplit>
    </Page>
  );
}
