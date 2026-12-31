/* Settings → Agents → Quota: which quotas and balances the HUD shows, and
 * where each is read from. One row for each agent with something to read,
 * whether or not a client of it is installed: what was read in a line and
 * whether the HUD shows it, or, in a line with a dot, why nothing was read
 * and what to do. A row opens, under it, where the reading comes from, each
 * account and window with its own switch and place, and, behind More, how
 * it is read: the reading level, a sign-in on the vendor's site, saved
 * credentials. One row is open at a time. */
import { useState } from "react";
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import {
  moneyAmount,
  snapshotLanguage,
  type Translate,
} from "@agent-hud/ui/format";
import { AgentLogo } from "../AgentLogo";
import { ExpandButton } from "../SettingsControls";
import {
  Footnote,
  MoreRows,
  Notice,
  Row,
  RowValue,
  Section,
} from "../SettingsPrimitives";
import { AgentAccounts } from "./AgentAccounts";
import { AgentWebSignIn } from "./AgentWebSignIn";
import { PanelBlocks } from "./PanelBlocks";
import type { QuotaItem } from "./quota-rows";
import {
  AccountOrigins,
  QuotaAccounts,
  QuotaSource,
  ThirdPartyApis,
} from "./QuotaSources";
import { mergedFrom } from "./steps";
import { usePerform } from "./use-perform";

interface Shared {
  t: Translate;
  snapshot: Snapshot;
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
}

/** What was read of an agent, in a line: its first account's windows, else
 * its first balance. */
export function summary(snapshot: Snapshot, item: QuotaItem) {
  if (item.windows) return item.windows;
  const balance = item.billing[0];
  return balance
    ? moneyAmount(balance.amount, balance.currency, snapshotLanguage(snapshot))
    : null;
}

/** Why an agent has nothing read, as its row says it: a line at most. */
function unreadWords(t: Translate, unread: NonNullable<QuotaItem["unread"]>) {
  return {
    signedOut: t("Sign-in ended"),
    failed: t("Could not be read"),
    noKey: t("No key saved yet"),
    nothing: t("Nothing read yet"),
  }[unread];
}

/** Where an agent's reading comes from, in a few words: the clients it was
 * read through, or the key the person saved. */
export function origin(t: Translate, snapshot: Snapshot, item: QuotaItem) {
  const clients = snapshot.clients ?? [];
  const through = new Set<string>();
  for (const account of item.accounts)
    for (const id of account.readBy ?? [])
      through.add(clients.find((client) => client.id === id)?.name ?? id);
  if (through.size) return [...through].join(" + ");
  return item.source.accountStatus?.configured ? t("Your saved key") : null;
}

export function QuotaList({
  items,
  first,
  ...shared
}: Shared & {
  items: QuotaItem[];
  /** The agent whose row is open at first. */
  first?: string | null;
}) {
  const { t, snapshot, layout, onLayout } = shared;
  const [open, setOpen] = useState<string | null>(first ?? null);
  const { pending, perform } = usePerform();
  const toggle = (id: string) => setOpen((now) => (now === id ? null : id));
  const show = (block: string, value: boolean) =>
    void perform(() =>
      onLayout({
        ...layout,
        blocks: {
          ...layout.blocks,
          [block]: { ...(layout.blocks?.[block] ?? {}), hidden: !value },
        },
      }),
    );
  return (
    <div data-guide="quota-list">
      <Section title={t("Quotas and balances")}>
        {items.map((item) => (
          <Row
            key={item.id}
            icon={<AgentLogo source={item.id} size={18} />}
            title={
              <button
                type="button"
                className="agents-row-open"
                aria-expanded={open === item.id}
                onClick={() => toggle(item.id)}
              >
                {item.name}
              </button>
            }
            subtitle={
              item.unread === "noKey" || item.unread === "nothing"
                ? unreadWords(t, item.unread)
                : undefined
            }
            detail={
              (item.unread === "signedOut" || item.unread === "failed") && (
                <span className="agents-row-issue">
                  {unreadWords(t, item.unread)}
                </span>
              )
            }
            below={
              open === item.id && <QuotaExpanded {...shared} item={item} />
            }
          >
            <RowValue>{summary(snapshot, item)}</RowValue>
            {item.block && (
              <Switch
                aria-label={t("Show {{agent}} on the HUD", {
                  agent: item.name,
                })}
                checked={item.shown}
                disabled={pending}
                onCheckedChange={(value) =>
                  item.block && show(item.block, value)
                }
              />
            )}
            <ExpandButton
              label={t("Quota of {{agent}}", { agent: item.name })}
              open={open === item.id}
              onClick={() => toggle(item.id)}
            />
          </Row>
        ))}
      </Section>
    </div>
  );
}

export function QuotaExpanded({
  t,
  snapshot,
  active,
  action,
  layout,
  onLayout,
  item,
}: Shared & { item: QuotaItem }) {
  const { pending, error, perform } = usePerform();
  const from = origin(t, snapshot, item);
  // One account read through several clients is one reading: said here.
  const merged = item.accounts.some((account) => mergedFrom(snapshot, account));
  const accounts = (
    <AgentAccounts
      t={t}
      snapshot={snapshot}
      source={item.source}
      active={active}
      action={action}
      layout={layout}
      onLayout={onLayout}
      perform={perform}
      pending={pending}
      panel={false}
      relays={!item.source.thirdPartyApis}
    />
  );
  const shared = { t, snapshot, item, action, perform, pending };
  // The agent's own reader says which way read each account; where it
  // does not, what the accounts say of the clients that read them.
  const told = item.accounts.some((account) => account.readFrom);
  // The chosen source says why itself, under its menu.
  const sources = item.source.accountStatus?.quotaSources;
  const sourceSays = sources?.ways.some(
    (way) => way.id === sources.choice && way.state === "unread" && way.reason,
  );
  return (
    <div className="agents-expanded">
      {/* What the reader said, in full, and the way to sign in again where
       * that is done in Agent HUD's own window. */}
      {item.unread && item.notice && !sourceSays && (
        <Notice tone={item.unread === "nothing" ? "info" : "warning"}>
          {item.notice}
        </Notice>
      )}
      {item.unread === "signedOut" && (
        <AgentWebSignIn
          t={t}
          source={item.source}
          action={action}
          perform={perform}
          pending={pending}
        />
      )}
      <QuotaSource {...shared} />
      {pending && <Notice>{t("Saving…")}</Notice>}
      {error && (
        <Notice tone="error">
          {t("This setting could not be saved.")} {error}
        </Notice>
      )}
      <AccountOrigins t={t} item={item} />
      {!told && from && (
        <Footnote>
          {merged
            ? t("Read through {{source}}, as one account.", { source: from })
            : t("Read through {{source}}.", { source: from })}
        </Footnote>
      )}
      <QuotaAccounts {...shared} />
      <ThirdPartyApis t={t} snapshot={snapshot} item={item} />
      {item.block ? (
        <>
          <PanelBlocks
            t={t}
            snapshot={snapshot}
            source={item.source}
            layout={layout}
            onLayout={onLayout}
            perform={perform}
            pending={pending}
          />
          <MoreRows label={t("More")}>{accounts}</MoreRows>
        </>
      ) : (
        // Nothing read yet: how to read it is all there is to show.
        accounts
      )}
    </div>
  );
}
