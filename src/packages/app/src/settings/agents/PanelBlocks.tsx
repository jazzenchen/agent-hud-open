/* "In the panel": what of one agent the hover panel shows on the screen chosen
 * on the Display page: its block and the block's place, its accounts, quota
 * windows and balances. Everything here is written to that screen's panel
 * layout. */
import { useState, type ReactNode } from "react";
import type {
  PanelBlockLayout,
  PanelLayout,
  Provider,
  Snapshot,
} from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import {
  inRowOrder,
  quotaAccountKey,
  quotaRowKey,
  vendorKey,
} from "@agent-hud/hud/model";
import {
  moneyAmount,
  snapshotLanguage,
  type Translate,
} from "@agent-hud/ui/format";
import { LinkButton } from "../SettingsControls";
import { Card, Row, Section } from "../SettingsPrimitives";
import { AccountCard } from "./AccountCard";
import { Grip, moveAmong, ReorderButtons } from "./Reorder";

export function PanelBlocks({
  t,
  snapshot,
  source,
  layout,
  onLayout,
  perform,
  pending,
  refreshRow,
  own = true,
}: {
  /** With its heading, the block's own switch and the controls that
   * reorder. Without: its cards alone, each window and balance with a
   * handle to move it by, for the Display page, whose row for the agent
   * has the switch. */
  own?: boolean;
  refreshRow?: ReactNode;
  t: Translate;
  snapshot: Snapshot;
  source: Provider;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  perform: (job: () => Promise<unknown>) => Promise<boolean>;
  pending: boolean;
}) {
  const [arrange, setArrange] = useState(false);
  const same = (vendor: string) => vendorKey(vendor) === vendorKey(source.id);
  const windows = snapshot.quotas.filter((quota) => same(quota.vendor));
  const billing = snapshot.billing.filter((account) => same(account.vendor));
  // The block a quota-less, balance-less agent still has in the panel is
  // named by the agent's id.
  const key =
    windows[0]?.vendor ?? (billing[0] ? `api:${billing[0].vendor}` : source.id);
  const block = layout.blocks?.[key] ?? {};
  const balanceKey = billing[0] ? `api:${billing[0].vendor}` : "";
  const balanceBlock = layout.blocks?.[balanceKey] ?? {};
  const profiles = (snapshot.accounts ?? []).filter((account) =>
    same(account.provider),
  );
  const accounts = [...new Set(windows.map(quotaAccountKey))];

  const changeBlockAt = (id: string, patch: Partial<PanelBlockLayout>) =>
    perform(() =>
      onLayout({
        ...layout,
        blocks: {
          ...layout.blocks,
          [id]: { ...(layout.blocks?.[id] ?? {}), ...patch },
        },
      }),
    );
  const changeBlock = (patch: Partial<PanelBlockLayout>) =>
    changeBlockAt(key, patch);
  const changeBalanceBlock = (patch: Partial<PanelBlockLayout>) =>
    changeBlockAt(balanceKey, patch);

  // The panel's block order, with blocks it has not placed yet at the end.
  const placed = layout.order ?? [];
  const availableKeys = [
    ...new Set([
      ...snapshot.quotas.map((quota) => quota.vendor),
      ...snapshot.billing.map((account) => `api:${account.vendor}`),
    ]),
  ];
  const order = [
    ...placed,
    ...availableKeys.filter((id) => !placed.includes(id)),
  ];

  // Each window once, by the key a layout writes for it, wherever the
  // layout's order names it by any of its keys.
  const windowOrder = [
    ...new Set(inRowOrder(windows, block.rows ?? []).map(quotaRowKey)),
  ];
  // Absent balances keep their place, so it survives a failed read.
  const balanceOrder = [
    ...new Set([...(balanceBlock.rows ?? []), ...billing.map((row) => row.id)]),
  ];
  const visibleBalanceOrder = balanceOrder.filter((id) =>
    billing.some((row) => row.id === id),
  );
  const balances = visibleBalanceOrder
    .map((id) => billing.find((item) => item.id === id))
    .filter((item): item is NonNullable<typeof item> => Boolean(item));

  const blockRow = (
    id: string,
    title: string,
    name: string,
    hidden: boolean | undefined,
    change: (patch: Partial<PanelBlockLayout>) => unknown,
  ) => {
    const at = order.indexOf(id);
    return (
      <Row title={title}>
        {arrange && (
          <ReorderButtons
            t={t}
            name={name}
            first={at <= 0}
            last={at < 0 || at === order.length - 1}
            disabled={pending}
            move={(direction) =>
              void perform(() =>
                onLayout({
                  ...layout,
                  order: moveAmong(order, order, id, direction),
                }),
              )
            }
          />
        )}
        <Switch
          aria-label={title}
          checked={!hidden}
          disabled={pending}
          onCheckedChange={(shown) => void change({ hidden: !shown })}
        />
      </Row>
    );
  };

  // The account a balance belongs to, by its name, when one is read.
  const balanceAccount = (id?: string | null) => {
    const profile = id ? profiles.find((account) => account.id === id) : null;
    return profile ? (profile.name ?? profile.label) : undefined;
  };
  const balanceRows = balances.map((item, index) => {
    const amount = moneyAmount(
      item.amount,
      item.currency,
      snapshotLanguage(snapshot),
    );
    const moveBalance = (direction: -1 | 1) =>
      void changeBalanceBlock({
        rows: moveAmong(balanceOrder, visibleBalanceOrder, item.id, direction),
      });
    return (
      <Row
        key={item.id}
        icon={
          !own && balances.length > 1 ? (
            <Grip
              t={t}
              name={`${item.label} ${amount}`}
              disabled={pending}
              move={moveBalance}
            />
          ) : undefined
        }
        title={item.label}
        subtitle={balanceAccount(item.accountId)}
        tag={amount}
      >
        {arrange && (
          <ReorderButtons
            t={t}
            name={`${item.label} ${amount}`}
            first={index === 0}
            last={index === balances.length - 1}
            disabled={pending}
            move={moveBalance}
          />
        )}
        <Switch
          checked={!(balanceBlock.hiddenRows ?? []).includes(item.id)}
          disabled={pending}
          aria-label={t("Show balance {{name}}", {
            name: `${item.label} ${amount}`,
          })}
          onCheckedChange={(show) =>
            void changeBalanceBlock({
              hiddenRows: show
                ? (balanceBlock.hiddenRows ?? []).filter((id) => id !== item.id)
                : [...new Set([...(balanceBlock.hiddenRows ?? []), item.id])],
            })
          }
        />
      </Row>
    );
  });

  const cards = (
    <>
      {(own ||
        (balanceKey === key && balanceRows.length > 0) ||
        (!windows.length && !billing.length)) && (
        <Card>
          {refreshRow}
          {own &&
            blockRow(
              key,
              t("Show in panel"),
              source.name,
              block.hidden,
              changeBlock,
            )}
          {balanceKey === key && balanceRows}
          {!windows.length && !billing.length && (
            <Row muted title={t("No quota or balance read yet")} />
          )}
        </Card>
      )}
      {accounts.map((account) => (
        <AccountCard
          key={account || "unknown"}
          t={t}
          snapshot={snapshot}
          account={account}
          accounts={accounts}
          profile={profiles.find((profile) => profile.id === account)}
          windows={windows}
          windowOrder={windowOrder}
          block={block}
          changeBlock={changeBlock}
          pending={pending}
          arrange={own ? arrange : "grip"}
        />
      ))}
      {balanceKey && balanceKey !== key && (
        <Card>
          {blockRow(
            balanceKey,
            t("Balances"),
            t("{{name}} balances", { name: source.name }),
            balanceBlock.hidden,
            changeBalanceBlock,
          )}
          {balanceRows}
        </Card>
      )}
    </>
  );
  if (!own) return cards;
  return (
    <Section
      plain
      title={t("In the panel")}
      footer={t("Applies to the screen chosen on the Display page.")}
      action={
        // The order is changed seldom: its controls come out when asked.
        <LinkButton onClick={() => setArrange((value) => !value)}>
          {arrange ? t("Done") : t("Change the order")}
        </LinkButton>
      }
    >
      {cards}
    </Section>
  );
}
