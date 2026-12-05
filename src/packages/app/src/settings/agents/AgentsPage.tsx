/* Settings → Agents, in two tabs. General settings, first: everything that
 * holds for every agent, changed once (approvals and answers, then agent
 * tools, with HUD tools for any other agent and the details behind hooks
 * and tools). Each agent: all of them, one row each, which open in place
 * for what the person decides for one; its name carries the number of
 * agents that need the person, so that shows from the other tab too. A link
 * names a tab ("agents/@general"), or an agent or client, whose row opens.
 * An agent's page of all its settings is for looking closer, reached from
 * its row; a vendor with several agents has a page for the accounts they
 * share. */
import { useLayoutEffect, useRef, useState } from "react";
import { Braces } from "lucide-react";
import type {
  ClientRow,
  NativeMethod,
  PanelLayout,
  Snapshot,
  SourcePreferences,
} from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { Segments, SmallButton } from "../SettingsControls";
import { Footnote, Notice, Page } from "../SettingsPrimitives";
import type { AgentPluginItem } from "../agent-plugins/types";
import { OtherAgentsCard } from "../agent-plugins/OtherAgentsCard";
import { DetailsSection } from "../agent-plugins/DetailsSection";
import { nativeClients } from "../agent-plugins/services";
import { ToolsSection } from "../agent-plugins/ToolsSection";
import { useHudTools, useMcpClients } from "../agent-plugins/use-status";
import { AgentList } from "./AgentList";
import { AgentDetail } from "./AgentDetail";
import { agentIssues, agentItems, enableCalls } from "./agent-rows";
import type { AgentClient } from "./agent-rows";
import { GroupDetail } from "./GroupDetail";
import { QuickSettings } from "./QuickSettings";
import { hookStep } from "./steps";
import { useAgentRows } from "./use-agent-rows";
import { usePerform } from "./use-perform";
import "./agents.css";

export interface AgentsPageProps {
  snapshot: Snapshot;
  /** Whether the window is on screen; Codex's model list reads only then. */
  active?: boolean;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  preferences: Record<string, SourcePreferences>;
  onPreferences: (source: string, patch: SourcePreferences) => Promise<unknown>;
  /** A product build's own agent tools, shown with Agent HUD's, and its
   * rows for a client, on the client's page. */
  items?: AgentPluginItem[];
  request: (method: string, params?: unknown) => Promise<unknown>;
  /** The client whose page opens first (a link to it); else the list. */
  open?: string | null;
}

type View = { kind: "list" } | { kind: "agent" | "group"; id: string };
/** The page's tabs, as a link names them after "@". */
const TABS = ["general", "agents"] as const;
type Tab = (typeof TABS)[number];

export default function AgentsPage({
  snapshot,
  active,
  action,
  layout,
  onLayout,
  preferences,
  onPreferences,
  items: plugins = [],
  request,
  open,
}: AgentsPageProps) {
  const t = useT();
  // A link names a tab, or a client or an agent, whose row opens.
  const linked = open?.startsWith("@") ? null : open;
  const first =
    snapshot.clients?.find((row) => row.id === linked)?.agent ?? linked;
  // A link to an agent opens the list; any other, the general settings.
  const [tab, setTab] = useState<Tab>(
    TABS.find((one) => `@${one}` === open) ?? (first ? "agents" : "general"),
  );
  const [view, setView] = useState<View>({ kind: "list" });
  const page = useRef<HTMLDivElement>(null);
  const tools = useHudTools(snapshot, action);
  // Which clients have HUD tools: the list's tags and each agent's row.
  const mcp = useMcpClients(nativeClients, active ?? true, t);
  // The order the runtime lists them in, so the list never jumps.
  const clients: ClientRow[] = snapshot.clients?.length
    ? snapshot.clients
    : snapshot.providers.map((provider) => ({
        id: provider.id,
        agent: provider.id,
        name: provider.name,
        group: provider.id,
        groupName: "",
        detected: provider.detected,
        enabled: provider.enabled,
      }));
  const members = (group: string) =>
    clients.filter((row) => group && row.group === group);
  // Where the list was scrolled to when an agent or vendor was opened, so
  // coming back lands there; null until a page is opened from it.
  const listTop = useRef<number | null>(null);
  const scroller = () => page.current?.closest(".settings-scroll");
  const go = (next: View) => {
    if (view.kind === "list") listTop.current = scroller()?.scrollTop ?? 0;
    setView(next);
  };
  // An agent's or vendor's page starts at its top; the list, where it was
  // left. Set once the page is drawn, so the list is tall enough again.
  useLayoutEffect(() => {
    if (listTop.current === null) return;
    scroller()?.scrollTo({ top: view.kind === "list" ? listTop.current : 0 });
  }, [view]);
  const back = () => go({ kind: "list" });
  const found = useAgentRows(snapshot, action);
  const items = agentItems(snapshot, found.rows);
  const { pending, error, setError, perform } = usePerform();
  const enable = (item: (typeof items)[number], value: boolean) =>
    void perform(async () => {
      for (const call of enableCalls(item, value))
        await action("set_provider", call);
    });
  // Saves where a client's program or application is, as written (null
  // forgets it), then looks again with it.
  const save = (client: AgentClient, path: string | null) =>
    void perform(async () => {
      await action("set_program_path", {
        client: client.id,
        path,
        surface: client.kind === "cli" ? "cli" : "app",
      });
      await found.reload();
    });
  const issues = agentIssues(items, (agent) => hookStep(snapshot, agent));
  // How many agents need the person: beside the list's tab, so it shows
  // from the general settings too.
  const needing = new Set(issues.map((issue) => issue.agent)).size;
  // The list's tab, by either name: the owner chooses between them.
  const names = {
    each: t("Each agent"),
    advanced: t("Advanced settings"),
  };
  const eachAgent = names.each;
  const agent =
    view.kind === "agent" ? items.find((item) => item.id === view.id) : null;
  const group = view.kind === "group" ? members(view.id) : [];
  // The agents of one vendor, where it has several: their accounts are set
  // on the vendor's page.
  const vendor = (id: string) =>
    new Set(members(id).map((row) => row.agent)).size > 1;

  return (
    <div className="agents-page" ref={page}>
      {agent?.source && agent.rows.length ? (
        // Keyed by agent, so a draft or an error never carries over.
        <AgentDetail
          key={agent.id}
          t={t}
          snapshot={snapshot}
          item={agent}
          save={save}
          enable={enable}
          active={active}
          action={action}
          layout={layout}
          onLayout={onLayout}
          preferences={preferences}
          onPreferences={onPreferences}
          back={back}
          openGroup={
            vendor(agent.group) && agent.groupName
              ? () => go({ kind: "group", id: agent.group })
              : undefined
          }
          clients={mcp}
          tools={tools}
          items={plugins.filter((item) => item.place !== "tools")}
          request={request}
        />
      ) : group.length ? (
        <GroupDetail
          key={`group:${group[0].group}`}
          t={t}
          snapshot={snapshot}
          clients={group}
          active={active}
          action={action}
          layout={layout}
          onLayout={onLayout}
          back={back}
        />
      ) : (
        <Page>
          <Segments
            label={t("Agents")}
            value={tab}
            options={[
              ["general", t("General settings")],
              ["agents", needing ? `${eachAgent} · ${needing}` : eachAgent],
            ]}
            change={(value) => setTab(value as Tab)}
          />
          {error && (
            <Notice
              tone="error"
              action={
                <SmallButton onClick={() => setError(null)}>
                  {t("Dismiss")}
                </SmallButton>
              }
            >
              {error}
            </Notice>
          )}
          {tab === "general" && (
            <>
              <Footnote>
                {t(
                  "For every agent. Each agent can be set differently on its own row.",
                )}
              </Footnote>
              <QuickSettings
                t={t}
                snapshot={snapshot}
                preferences={preferences}
                action={action}
              />
              <ToolsSection
                tools={tools}
                groups={plugins.filter((item) => item.place === "tools")}
                snapshot={snapshot}
                action={action}
                request={request}
                active={active ?? true}
                t={t}
              />
              <OtherAgentsCard
                json={mcp.status?.json}
                icon={<Braces size={16} strokeWidth={1.8} />}
                t={t}
              />
              <DetailsSection
                snapshot={snapshot}
                clients={mcp.status}
                tools={tools}
                t={t}
              />
            </>
          )}
          {tab === "agents" && (
            <AgentList
              t={t}
              snapshot={snapshot}
              items={items}
              issues={issues}
              found={found}
              pending={pending}
              enable={enable}
              openAll={(id) => go({ kind: "agent", id })}
              save={save}
              action={action}
              layout={layout}
              onLayout={onLayout}
              first={first}
            />
          )}
        </Page>
      )}
    </div>
  );
}
