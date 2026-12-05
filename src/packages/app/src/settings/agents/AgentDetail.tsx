/* All of one agent's settings, for looking closer; what the person usually
 * decides for it is on its row in the list. What of it is on this computer
 * (each app with its path, version and a place to set the path, and a
 * switch of its own), what Agent HUD can do with it now and through which
 * channel, the features it uses with what Agent HUD puts into it, and its
 * accounts: in full when it is its vendor's only agent, else as a list that
 * leads to the vendor's page, where they are set. */
import { ChevronLeft } from "lucide-react";
import type {
  NativeMethod,
  PanelLayout,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import { AgentLogo } from "../AgentLogo";
import { LinkButton } from "../SettingsControls";
import { Notice, Page, Pill, Section } from "../SettingsPrimitives";
import type { Translate } from "@agent-hud/ui/format";
import { AgentAbilities } from "./AgentAbilities";
import { AgentAccounts } from "./AgentAccounts";
import { AgentWebSignIn } from "./AgentWebSignIn";
import type { AgentItem } from "./agent-rows";
import { ClientAccounts } from "./ClientSections";
import { ClientFeatures } from "./ClientFeatures";
import { useClientInstalls } from "./ClientInstalls";
import { ClientLine } from "./ClientLine";
import type { SavePath } from "./ClientPath";
import type { AgentPluginItem } from "../agent-plugins/types";
import type { HudTools, McpClients } from "../agent-plugins/use-status";
import { hookStep } from "./steps";
import { usePerform } from "./use-perform";

export interface AgentDetailProps {
  t: Translate;
  snapshot: Snapshot;
  /** The agent this page sets, with its clients. */
  item: AgentItem;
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
  // An agent's apps each keep a switch where the snapshot tells them apart.
  const several = item.rows.length > 1;
  // Its accounts, in full; a vendor with several agents sets them on the
  // vendor's page.
  const accounts =
    openGroup && first ? (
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
      <Section title={t("On this computer")} footer={footer}>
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
      {first && (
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
          part="uses"
        />
      )}
      {accounts}
    </Page>
  );
}
