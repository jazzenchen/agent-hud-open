/* One agent's page under Quota, everything in the open: where its reading
 * comes from and how far Agent HUD may go to read it, its accounts apart or
 * as one, what the panel shows of each account and window, the APIs it
 * goes through, and more accounts or credentials to read. Nothing here
 * opens to show more; what the person need not decide is not on the page
 * (the block's place among the others, the order of its windows, the
 * models of the token chart). */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import AccountHomes from "../AccountHomes";
import AntigravityAccounts from "../AntigravityAccounts";
import { AgentQuotaReading } from "../agents/AgentQuotaReading";
import { AgentRelays } from "../agents/AgentRelays";
import { AgentWebSignIn } from "../agents/AgentWebSignIn";
import { Connection } from "../agents/Connection";
import { CopilotQuota } from "../agents/CopilotQuota";
import { PanelBlocks } from "../agents/PanelBlocks";
import type { QuotaItem } from "../agents/quota-rows";
import { origin } from "../agents/QuotaList";
import {
  AccountOrigins,
  QuotaAccounts,
  QuotaSource,
  ThirdPartyApis,
} from "../agents/QuotaSources";
import { mergedFrom } from "../agents/steps";
import { usePerform } from "../agents/use-perform";
import { Footnote, Notice } from "../SettingsPrimitives";

export function BrandQuota({
  t,
  snapshot,
  action,
  layout,
  onLayout,
  item,
}: {
  t: Translate;
  snapshot: Snapshot;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  item: QuotaItem;
}) {
  const { pending, perform } = usePerform();
  const source = item.source;
  const from = origin(t, snapshot, item);
  const merged = item.accounts.some((account) => mergedFrom(snapshot, account));
  // The agent's own reader says which way read each account; where it does
  // not, what the accounts say of the clients that read them.
  const told = item.accounts.some((account) => account.readFrom);
  // The chosen source says why itself, under its menu.
  const sources = source.accountStatus?.quotaSources;
  const sourceSays = sources?.ways.some(
    (way) => way.id === sources.choice && way.state === "unread" && way.reason,
  );
  const shared = { t, snapshot, item, action, perform, pending };
  const settings = snapshot.settings;
  return (
    <>
      {item.unread && item.notice && !sourceSays && (
        <Notice tone={item.unread === "nothing" ? "info" : "warning"}>
          {item.notice}
        </Notice>
      )}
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
          <AgentQuotaReading
            t={t}
            snapshot={snapshot}
            source={source}
            action={action}
            perform={perform}
            pending={pending}
          />
          <AccountOrigins t={t} item={item} />
          {!told && from && (
            <Footnote>
              {merged
                ? t("Read through {{source}}, as one account.", {
                    source: from,
                  })
                : t("Read through {{source}}.", { source: from })}
            </Footnote>
          )}
        </div>
        <QuotaAccounts {...shared} flat />
        {item.block && (
          <PanelBlocks
            t={t}
            snapshot={snapshot}
            source={source}
            layout={layout}
            onLayout={onLayout}
            perform={perform}
            pending={pending}
            own={false}
          />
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
