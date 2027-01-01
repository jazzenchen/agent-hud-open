/* One agent's page under Quota, everything in the open: where its reading
 * comes from and how far Agent HUD may go to read it, the accounts read
 * and through what, which of its accounts and windows the panel shows on
 * the screen chosen on the HUD page, the APIs it goes through, and more
 * accounts or credentials to read. Where its block sits among the other
 * agents' is on the Panel page. */
import { useState } from "react";
import type {
  BrandRow,
  NativeMethod,
  PanelLayout,
  Snapshot,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import AccountHomes from "../AccountHomes";
import AntigravityAccounts from "../AntigravityAccounts";
import { AgentQuotaPace } from "../agents/AgentQuotaPace";
import { AgentQuotaReading } from "../agents/AgentQuotaReading";
import { AgentRelays } from "../agents/AgentRelays";
import { AgentWebSignIn } from "../agents/AgentWebSignIn";
import { Connection } from "../agents/Connection";
import { CopilotQuota } from "../agents/CopilotQuota";
import type { QuotaItem } from "../agents/quota-rows";
import { PanelBlocks } from "../agents/PanelBlocks";
import { origin } from "../agents/QuotaList";
import {
  QuotaAccounts,
  QuotaSource,
  ThirdPartyApis,
} from "../agents/QuotaSources";
import { usePerform } from "../agents/use-perform";
import { SmallButton } from "../SettingsControls";
import { QuotaRefresh } from "./QuotaRefresh";
import { Card, Notice, Row, Section } from "../SettingsPrimitives";

export function BrandQuota({
  t,
  snapshot,
  action,
  item,
  brand,
  layout,
  onLayout,
}: {
  t: Translate;
  snapshot: Snapshot;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  item: QuotaItem;
  /** The agent as Messages lists it: its engines found here. */
  brand?: BrandRow;
  /** The selected screen's panel layout, and the way to save it. */
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
}) {
  const { pending, error, perform } = usePerform();
  const source = item.source;
  const from = origin(t, snapshot, item);
  // Each account once: one read through several clients is one row.
  const accounts = item.accounts.filter((account) => !account.mergedInto);
  // The chosen source says why itself, under its menu; chosen by engine
  // there is no menu, and the notice names the choice.
  const sources = source.accountStatus?.quotaSources;
  // An engine chosen alone that is not on this computer reads nothing,
  // whatever its reader says: said so, plainly.
  const pinned = sources?.engineChoice;
  const missing =
    Boolean(brand) &&
    pinned !== undefined &&
    pinned !== "smart" &&
    !brand?.engines.some(
      (engine) => engine.kind === pinned && engine.install?.found,
    );
  // On the agent's own page, the notice worded for it, where the reader
  // gives one (`noticeHere`): the panel's points at this page, by a path
  // the person is already on.
  const status = source.accountStatus as
    | (NonNullable<typeof source.accountStatus> & {
        noticeHere?: string | null;
      })
    | undefined;
  const chosen = sources?.ways.find(
    (way) => way.id === sources.choice && way.state === "unread",
  );
  const notice = missing
    ? t("The engine chosen above is not on this computer.")
    : chosen?.reason || status?.noticeHere || item.notice;
  const shared = { t, snapshot, item, action, perform, pending };
  const settings = snapshot.settings;
  const refreshRow = (
    <QuotaRefresh
      key={source.id}
      t={t}
      snapshot={snapshot}
      source={source}
      quotas={item.quotas}
      hasBalance={item.billing.length > 0}
      notice={notice}
      refresh={() => action("refresh", { provider: source.id })}
    />
  );
  return (
    <>
      <AgentWebSignIn
        t={t}
        source={source}
        action={action}
        perform={perform}
        pending={pending}
      />
      {/* The agent's data is read while any of its clients is on. */}
      <div
        className={`agents-detail-rest${source.enabled ? "" : " is-off"}`}
        inert={!source.enabled}
      >
        <div className="brand-group">
          <QuotaSource {...shared} flat />
          {pending && <Notice>{t("Saving…")}</Notice>}
          {error && (
            <Notice tone="error">
              {t("This setting could not be saved.")} {error}
            </Notice>
          )}
          <AgentQuotaReading
            t={t}
            snapshot={snapshot}
            source={source}
            action={action}
            perform={perform}
            pending={pending}
          />
        </div>
        <AgentQuotaPace
          t={t}
          snapshot={snapshot}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
        />
        {accounts.length > 0 && (
          <Section title={t("Accounts")}>
            {accounts.map((account) => (
              <Row
                key={account.id}
                title={account.name ?? account.label ?? account.id}
                subtitle={[
                  account.planLabel ?? account.plan,
                  account.readFrom
                    ? t("Read through {{source}}.", {
                        source: account.readFrom.name,
                      })
                    : from
                      ? t("Read through {{source}}.", { source: from })
                      : null,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              />
            ))}
          </Section>
        )}
        {!item.block && <Card>{refreshRow}</Card>}
        {item.block && (
          <>
            <QuotaAccounts {...shared} flat />
            <PanelBlocks
              refreshRow={refreshRow}
              t={t}
              snapshot={snapshot}
              source={source}
              layout={layout}
              onLayout={onLayout}
              perform={perform}
              pending={pending}
            />
          </>
        )}
        <ThirdPartyApis t={t} snapshot={snapshot} item={item} />
        {!source.thirdPartyApis && (
          <AgentRelays t={t} snapshot={snapshot} source={source} />
        )}
        {source.id === "codex" && (
          <AccountHomes
            t={t}
            label={t("More Codex accounts")}
            variable="CODEX_HOME"
            placeholder="~/.codex-work"
            homes={settings.codexHomes ?? []}
            onSave={(homes) =>
              action("set_setting", { key: "codexHomes", value: homes })
            }
          />
        )}
        {source.id === "claude" && (
          <AccountHomes
            t={t}
            label={t("More Claude Code accounts")}
            variable="CLAUDE_CONFIG_DIR"
            placeholder="~/.claude-work"
            homes={settings.claudeHomes ?? []}
            onSave={(homes) =>
              action("set_setting", { key: "claudeHomes", value: homes })
            }
          />
        )}
        {source.id === "antigravity" && (
          <AntigravityAccounts
            t={t}
            settings={settings.antigravityCliSettings ?? []}
            action={action}
          />
        )}
        {source.id === "copilot" && (
          <CopilotQuota
            t={t}
            snapshot={snapshot}
            action={action}
            perform={perform}
            pending={pending}
          />
        )}
        <Connection
          t={t}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
        />
      </div>
    </>
  );
}

/** Reads every agent again now, as the panel's "Read all agents again"
 * does: a read the person asked for, so a reader that runs only then
 * (Antigravity's /usage) runs too. */
export function RefreshButton({
  t,
  refresh,
}: {
  t: Translate;
  refresh: () => Promise<unknown>;
}) {
  const [running, setRunning] = useState(false);
  return (
    <SmallButton
      disabled={running}
      onClick={() => {
        setRunning(true);
        void refresh()
          .catch(() => undefined)
          .finally(() => setRunning(false));
      }}
    >
      {running ? t("Refreshing…") : t("Refresh")}
    </SmallButton>
  );
}
