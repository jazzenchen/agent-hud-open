/* Settings → Agents → Quota: the agents whose quota or balance Agent HUD
 * reads, a row each with whether the HUD shows it, and the chosen agent's
 * own page: where its reading comes from, its accounts and windows, and
 * how it is read. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { quotaItems } from "../agents/quota-rows";
import { usePerform } from "../agents/use-perform";
import { Page } from "../SettingsPrimitives";
import { BrandQuota } from "./BrandQuota";
import { BrandSplit, type BrandListItem } from "./BrandSplit";
import { useBrandRows } from "./use-brand-rows";

export function QuotaPage({
  snapshot,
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
  const unordered = (found.rows ?? []).flatMap((row) => {
    const item = read.find((one) => row.quota.includes(one.id));
    return item ? [{ row, item }] : [];
  });
  // The list is in the panel's order: the blocks the layout has placed,
  // then those it has not, then the agents with nothing in the panel yet.
  const placed = layout.order ?? [];
  const place = (block: string | null) =>
    block === null
      ? Infinity
      : placed.includes(block)
        ? placed.indexOf(block)
        : placed.length;
  const rows = unordered
    .map((one, index) => ({ ...one, index }))
    .sort(
      (a, b) => place(a.item.block) - place(b.item.block) || a.index - b.index,
    );
  const items: BrandListItem[] = rows.map(({ row, item }) => {
    const failed = item.unread === "signedOut" || item.unread === "failed";
    return {
      id: row.id,
      name: row.name,
      absent: !row.here && Boolean(item.unread),
      on: item.block ? item.shown : undefined,
      fixed: !item.block,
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
  // The rows in their new order are the panel's blocks in theirs; blocks
  // with no row here (a balance block beside a quota block) keep their
  // places after them.
  const reorder = (ids: string[]) => {
    const blocks = ids.flatMap((id) => {
      const block = rows.find(({ row }) => row.id === id)?.item.block;
      return block ? [block] : [];
    });
    void perform(() =>
      onLayout({
        ...layout,
        order: [...blocks, ...placed.filter((id) => !blocks.includes(id))],
      }),
    );
  };
  return (
    <Page>
      <BrandSplit
        reorder={reorder}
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
            <BrandQuota
              key={id}
              t={t}
              snapshot={snapshot}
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
