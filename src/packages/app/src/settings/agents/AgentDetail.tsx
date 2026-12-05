/* One agent's own page, for looking closer and for what few people change:
 * what of it is on this computer (each app with its path, version and a
 * place to set the path), the route it is used through where one must be
 * turned on, what Agent HUD can do with it now and through which channel,
 * its approvals and the other features it uses, and its accounts: in full
 * when it is its vendor's only agent, else as a list that leads to the
 * vendor's page, where they are set. */
import { ChevronLeft, RefreshCw } from "lucide-react";
import type {
  NativeMethod,
  PanelLayout,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import { Button } from "@agent-hud/ui/components/button";
import { Switch } from "@agent-hud/ui/components/switch";
import { AgentLogo } from "../AgentLogo";
import { LinkButton, SmallButton } from "../SettingsControls";
import { Notice, Page, Pill, Section } from "../SettingsPrimitives";
import { Details } from "../SettingsSteps";
import type { Translate } from "@agent-hud/ui/format";
import { AgentAbilities, unavailable } from "./AgentAbilities";
import { AgentAccounts } from "./AgentAccounts";
import { AgentIssues } from "./AgentIssues";
import { AgentRoute } from "./AgentRoute";
import { AgentWebSignIn } from "./AgentWebSignIn";
import type { AgentItem, Issue } from "./agent-rows";
import { ClientAccounts } from "./ClientSections";
import { ClientFeatures } from "./ClientFeatures";
import { useClientInstalls } from "./ClientInstalls";
import { ClientLine } from "./ClientLine";
import type { SavePath } from "./ClientPath";
import type { AgentPluginItem } from "../agent-plugins/types";
import type { HudTools, McpClients } from "../agent-plugins/use-status";
import { setHere } from "./features";
import { hookStep } from "./steps";
import type { useAgentRows } from "./use-agent-rows";
import { usePerform } from "./use-perform";

export interface AgentDetailProps {
  t: Translate;
  snapshot: Snapshot;
  /** The agent this page sets, with its clients. */
  item: AgentItem;
  /** What it needs the person for. */
  issues: Issue[];
  found: ReturnType<typeof useAgentRows>;
  save: SavePath;
  enable: (item: AgentItem, value: boolean) => void;
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  preferences: Record<string, SourcePreferences>;
  onPreferences: (source: string, patch: SourcePreferences) => Promise<unknown>;
  /** Back to the list of agents. */
  back: () => void;
  /** Opens the vendor's page; none for a vendor of this one agent, whose
   * accounts this page shows itself. */
  openGroup?: () => void;
  /** Which clients have HUD tools, and the app-wide switch for them. */
  clients: McpClients;
  tools: HudTools;
  /** A product build's own rows for this agent. */
  items: AgentPluginItem[];
  request: (method: string, params?: unknown) => Promise<unknown>;
}

/** Where the agent stands, as the pill beside its name says it. */
function standing(t: Translate, item: AgentItem) {
  return item.standing === "talks" ? (
    <Pill tone="green">{t("Can talk")}</Pill>
  ) : item.standing === "readOnly" ? (
    <Pill tone="blue">{t("Read only")}</Pill>
  ) : (
    <Pill>{t("Not found")}</Pill>
  );
}

export function AgentDetail({
  t,
  snapshot,
  item,
  issues,
  found,
  save,
  enable,
  active,
  action,
  layout,
  onLayout,
  preferences,
  onPreferences,
  back,
  openGroup,
  clients,
  tools,
  items,
  request,
}: AgentDetailProps) {
  const { pending, error, setError, perform } = usePerform();
  const source = item.source!;
  // The client whose plugin and HUD tools the agent's clients share.
  const first = item.rows[0];
  const installs = useClientInstalls({
    client: first,
    snapshot,
    clients,
    tools,
    items,
    request,
    active: active ?? true,
    t,
  });
  // The step the agent wants before it runs Agent HUD's hooks, or that it
  // gets none on this system: a card above while the agent says it waits
  // for it, else a line under its switch.
  const step = hookStep(snapshot, source.id);
  const footer =
    [source.notice, step && !step.waiting ? step.text : null]
      .filter(Boolean)
      .join(" ") || undefined;
  const refreshLabel = t("Read all agents again");
  // An agent's apps each keep a switch where the snapshot tells them apart.
  const several = item.rows.length > 1;
  const ownApprovals = setHere(
    snapshot.settings,
    item.rows.map((row) => row.id),
  );
  const broken = unavailable(item);
  const features = (part: "approvals" | "uses") =>
    first && (
      <ClientFeatures
        t={t}
        snapshot={snapshot}
        clients={item.rows}
        action={action}
        preferences={preferences}
        onPreferences={onPreferences}
        perform={perform}
        pending={pending}
        installs={installs}
        part={part}
      />
    );
  // What the person decides about its accounts, or how they are read. A
  // vendor with several agents sets them on the vendor's page.
  const accounts = (part: "main" | "more") =>
    openGroup && first ? (
      part === "main" && (
        <>
          {/* A web sign-in for the quota stays here too, where the notice
           * asking for it shows, not only on the vendor's page. */}
          <AgentWebSignIn
            t={t}
            source={source}
            action={action}
            perform={perform}
            pending={pending}
          />
          <ClientAccounts
            t={t}
            snapshot={snapshot}
            client={first}
            openGroup={openGroup}
          />
        </>
      )
    ) : (
      <AgentAccounts
        t={t}
        snapshot={snapshot}
        source={source}
        active={active}
        action={action}
        layout={layout}
        onLayout={onLayout}
        perform={perform}
        pending={pending}
        part={part}
      />
    );

  return (
    <Page>
      <div className="agents-back">
        <LinkButton onClick={back}>
          <ChevronLeft size={13} />
          {t("Agents")}
        </LinkButton>
      </div>
      <header className="agents-detail-header">
        <AgentLogo source={item.id} size={24} />
        <div className="agents-detail-title">
          <h2>{item.name}</h2>
          {item.turnEndOnly && (
            <p>{t("A message reaches it when one of its turns ends.")}</p>
          )}
        </div>
        {standing(t, item)}
        <Switch
          aria-label={t("Enable {{agent}}", { agent: item.name })}
          checked={item.enabled}
          disabled={pending}
          onCheckedChange={(value) => enable(item, value)}
        />
      </header>
      {error && (
        <Notice
          tone="error"
          action={
            <LinkButton onClick={() => setError(null)}>
              {t("Dismiss")}
            </LinkButton>
          }
        >
          {error}
        </Notice>
      )}
      <AgentIssues
        t={t}
        issues={issues}
        items={[item]}
        action={action}
        pending={pending}
        checking={found.checking}
        recheck={() => void found.recheck()}
        save={save}
      />
      <AgentRoute
        t={t}
        source={source}
        action={action}
        perform={perform}
        pending={pending}
        footer={
          item.cliFirst &&
          source.route?.choices.some((one) => one.id === "languageServer")
            ? t(
                "Its command line is used first. With the local language server on, it handles the sessions already in the desktop app.",
              )
            : undefined
        }
      />
      {/* Its approvals show here only where they were set for it alone;
       * otherwise they follow the setting for every agent, and sit with
       * the details. */}
      {ownApprovals && features("approvals")}
      {accounts("main")}
      <Details
        title={t("Details")}
        summary={
          broken > 0 ? (
            <Pill tone="orange">
              {t("{{count}} not available", { count: broken })}
            </Pill>
          ) : undefined
        }
      >
        <Section
          title={t("On this computer")}
          footer={footer}
          action={
            <>
              <SmallButton
                disabled={found.checking}
                onClick={() => void found.recheck()}
              >
                {t("Check again")}
              </SmallButton>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={refreshLabel}
                title={refreshLabel}
                disabled={pending}
                onClick={() => void perform(() => action("refresh"))}
              >
                <RefreshCw size={14} />
              </Button>
            </>
          }
        >
          {item.clients.map((client) => (
            <ClientLine
              key={`${client.id}:${client.kind}`}
              t={t}
              client={client}
              pending={pending}
              save={save}
            >
              {several && client.row && (
                <Switch
                  aria-label={t("Enable {{agent}}", { agent: client.name })}
                  checked={client.row.enabled}
                  disabled={pending}
                  onCheckedChange={(value) =>
                    void perform(() =>
                      action("set_provider", { id: client.id, enabled: value }),
                    )
                  }
                />
              )}
            </ClientLine>
          ))}
        </Section>
        <AgentAbilities t={t} item={item} />
        {!ownApprovals && features("approvals")}
        {features("uses")}
        {accounts("more")}
      </Details>
    </Page>
  );
}
