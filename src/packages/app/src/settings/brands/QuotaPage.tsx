/* Settings → Agents → Quota: the agents whose quota or balance Agent HUD
 * reads, a row each with what was read, and the chosen agent's own page:
 * where its reading comes from, how far the reading may go, its accounts,
 * and which of them the panel shows. The order of the agents' blocks is on
 * the Panel page. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { quotaItems } from "../agents/quota-rows";
import { summary } from "../agents/QuotaList";
import { Notice, Page } from "../SettingsPrimitives";
import { BrandQuota, RefreshButton } from "./BrandQuota";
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
  const read = quotaItems(snapshot, layout);
  // A brand's quota is its account readers' readings; the first reader
  // with something to show stands for the row.
  const rows = (found.rows ?? []).flatMap((row) => {
    const item = read.find((one) => row.quota.includes(one.id));
    return item ? [{ row, item }] : [];
  });
  // An agent with a quota and nothing read of it is listed all the same:
  // under "Not installed" where it is not on this computer, as on the
  // Messages page, else with the others, as not read yet.
  const unread = (found.rows ?? []).filter(
    (row) => row.quota.length > 0 && !rows.some((one) => one.row.id === row.id),
  );
  const present: BrandListItem[] = rows.map(({ row, item }) => {
    // A sign-in that ended keeps its last reading: said, not shown as now.
    const ended = item.source.accountStatus?.failure === "signedOut";
    const failed =
      ended || item.unread === "signedOut" || item.unread === "failed";
    return {
      id: row.id,
      // A link may name the agent by its quota's id (the Panel page's rows).
      aliases: row.quota,
      name: row.name,
      absent: !row.here && Boolean(item.unread),
      value: ended ? t("Sign-in ended") : summary(snapshot, item),
      dot: failed ? "orange" : item.unread ? "gray" : "green",
      dotLabel: ended
        ? t("Sign-in ended")
        : failed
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
    ...unread.map((row) => ({
      id: row.id,
      name: row.name,
      absent: !row.here,
      dot: "gray" as const,
      dotLabel: row.here ? t("Nothing read yet") : t("Not installed"),
    })),
    // Installed, with no quota to read: listed all the same, quietly.
    ...(found.rows ?? [])
      .filter((row) => row.here && row.quota.length === 0)
      .map((row) => ({
        id: row.id,
        name: row.name,
        quiet: true,
        dot: "gray" as const,
        dotLabel: t("No quota to read"),
      })),
  ].sort((one, other) => place(one.id) - place(other.id));
  return (
    <Page>
      <BrandSplit
        items={items}
        loading={found.loading}
        first={open}
        quietTitle={t("No quota to read")}
        headerAction={() => (
          <RefreshButton t={t} refresh={() => action("refresh")} />
        )}
      >
        {(id) => {
          const pair = rows.find(({ row }) => row.id === id);
          const item = pair?.item;
          return item ? (
            <BrandQuota
              key={id}
              t={t}
              snapshot={snapshot}
              action={action}
              item={item}
              brand={pair?.row}
              layout={layout}
              onLayout={onLayout}
            />
          ) : (
            <Notice>
              {found.rows?.find((row) => row.id === id)?.quota.length === 0
                ? t("This agent has no quota that Agent HUD can read.")
                : found.rows?.find((row) => row.id === id)?.here
                  ? t("Nothing read yet")
                  : t(
                      "Not on this computer, so there is nothing of it to read yet.",
                    )}
            </Notice>
          );
        }}
      </BrandSplit>
    </Page>
  );
}
