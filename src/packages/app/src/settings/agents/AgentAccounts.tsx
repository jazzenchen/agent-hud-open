/* One agent's accounts: where they come from, what the panel shows of them,
 * the relays they go through and the API credentials they are read with. An
 * agent's account is shared by its clients, so this sits on its vendor's
 * page when the vendor has several clients, and on the client's own page
 * otherwise. */
import type {
  NativeMethod,
  PanelLayout,
  Provider,
  Snapshot,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import AccountHomes from "../AccountHomes";
import AntigravityAccounts from "../AntigravityAccounts";
import { CodexModelSettings } from "../CodexModelSettings";
import { PanelBlocks } from "./PanelBlocks";
import { AgentQuotaReading } from "./AgentQuotaReading";
import { AgentRelays } from "./AgentRelays";
import { AgentWebSignIn } from "./AgentWebSignIn";
import { Connection } from "./Connection";
import { CopilotQuota } from "./CopilotQuota";
import type { Perform } from "./use-perform";

export function AgentAccounts({
  t,
  snapshot,
  source,
  active,
  action,
  layout,
  onLayout,
  perform,
  pending,
  part,
  panel = true,
  relays = true,
}: {
  /** Only what the person decides about the account (what the panel shows
   * of it, a sign-in it asks for, its credentials), or only how it is read;
   * both where none is named. */
  part?: "main" | "more";
  /** Without what the panel shows of it, where that is drawn elsewhere. */
  panel?: boolean;
  /** Without its relays, where they are listed as third-party APIs. */
  relays?: boolean;
  t: Translate;
  snapshot: Snapshot;
  source: Provider;
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  perform: Perform;
  pending: boolean;
}) {
  const main = part !== "more";
  const blocks = main && panel;
  const more = part !== "main";
  return (
    // The agent's data is read while any of its clients is on.
    <div
      className={`agents-detail-rest${source.enabled ? "" : " is-off"}`}
      inert={!source.enabled}
    >
      {more && source.id === "codex" && (
        <AccountHomes
          t={t}
          label={t("More Codex accounts")}
          variable="CODEX_HOME"
          placeholder="~/.codex-work"
          homes={snapshot.settings.codexHomes ?? []}
          onSave={(homes) =>
            action("set_setting", { key: "codexHomes", value: homes })
          }
        />
      )}
      {more && source.id === "claude" && (
        <AccountHomes
          t={t}
          label={t("More Claude Code accounts")}
          variable="CLAUDE_CONFIG_DIR"
          placeholder="~/.claude-work"
          homes={snapshot.settings.claudeHomes ?? []}
          onSave={(homes) =>
            action("set_setting", { key: "claudeHomes", value: homes })
          }
        />
      )}
      {more && source.id === "antigravity" && (
        <AntigravityAccounts
          t={t}
          settings={snapshot.settings.antigravityCliSettings ?? []}
          action={action}
        />
      )}
      {main && source.id === "copilot" && (
        <CopilotQuota
          t={t}
          snapshot={snapshot}
          action={action}
          perform={perform}
          pending={pending}
        />
      )}
      {more && (
        <AgentQuotaReading
          t={t}
          snapshot={snapshot}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
        />
      )}
      {blocks && (
        <PanelBlocks
          t={t}
          snapshot={snapshot}
          source={source}
          layout={layout}
          onLayout={onLayout}
          perform={perform}
          pending={pending}
        />
      )}
      {more && source.id === "codex" && (
        <CodexModelSettings
          snapshot={snapshot}
          action={action}
          active={active}
          layout={layout}
          onLayout={onLayout}
        />
      )}
      {more && relays && (
        <AgentRelays t={t} snapshot={snapshot} source={source} />
      )}
      {main && (
        <AgentWebSignIn
          t={t}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
        />
      )}
      {main && (
        <Connection
          t={t}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
        />
      )}
    </div>
  );
}
