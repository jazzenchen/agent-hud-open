/* The agents, one row each whatever their clients, in two groups: those
 * with an app on this computer, the ones Agent HUD can talk to first, and
 * those with none, dimmed. A row says which apps were found, its quota in a
 * line and whether it is on; one that needs the person says so in a line
 * with a dot, and no other row carries a mark. Clicking a row opens, under
 * it, what the person decides for that agent (`AgentExpanded`); one row is
 * open at a time, so the list never grows by more than one agent. */
import { useState, type ReactNode } from "react";
import { vendorKey } from "@agent-hud/hud/model";
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import type { Translate } from "@agent-hud/ui/format";
import { AgentLogo } from "../AgentLogo";
import { ExpandButton } from "../SettingsControls";
import { Row, RowValue, Section } from "../SettingsPrimitives";
import { AgentExpanded, setApart } from "./AgentExpanded";
import { issueWords } from "./AgentIssues";
import {
  pageIssues,
  quotaLine,
  type AgentClient,
  type AgentItem,
  type Issue,
} from "./agent-rows";
import type { SavePath } from "./ClientPath";
import type { useAgentRows } from "./use-agent-rows";

/** A client's kind in a word, as an agent's row lists the ones here. */
export function kindName(t: Translate, client: AgentClient) {
  return client.kind === "desktop"
    ? t("Desktop app")
    : client.kind === "ide"
      ? t("IDE")
      : t("Command line");
}

/** The line under an agent's name: the clients found here, the desktop
 * app's own copy of a command line marked as such, then whether Agent HUD
 * talks to it or only reads it. */
function clientsLine(t: Translate, item: AgentItem) {
  const here = item.clients
    .filter((client) => client.here)
    .map((client) =>
      client.install?.source === "app" && client.kind === "cli"
        ? t("{{kind}} (from the desktop app)", { kind: kindName(t, client) })
        : kindName(t, client),
    );
  const stands = item.standing === "talks" ? t("Can talk") : t("Read only");
  return [...here, stands].join(" · ");
}

export function AgentList({
  t,
  snapshot,
  items,
  issues,
  found,
  pending,
  enable,
  openAll,
  save,
  action,
  layout,
  onLayout,
  first,
}: {
  t: Translate;
  snapshot: Snapshot;
  items: AgentItem[];
  issues: Issue[];
  found: ReturnType<typeof useAgentRows>;
  pending: boolean;
  enable: (item: AgentItem, value: boolean) => void;
  /** Opens an agent's page of all its settings. */
  openAll: (id: string) => void;
  save: SavePath;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  /** The agent whose row is open at first (a link to it). */
  first?: string | null;
}) {
  const [open, setOpen] = useState<string | null>(first ?? null);
  const toggle = (id: string) => setOpen((now) => (now === id ? null : id));
  const expanded = (item: AgentItem) =>
    open === item.id && (
      <AgentExpanded
        t={t}
        snapshot={snapshot}
        item={item}
        issues={pageIssues(item, issues)}
        found={found}
        save={save}
        action={action}
        layout={layout}
        onLayout={onLayout}
        openAll={() => openAll(item.id)}
      />
    );
  const name = (item: AgentItem, extra?: ReactNode) => (
    <>
      <button
        type="button"
        className="agents-row-open"
        aria-expanded={open === item.id}
        onClick={() => toggle(item.id)}
      >
        {item.name}
      </button>
      {extra}
    </>
  );
  const arrow = (item: AgentItem) => (
    <ExpandButton
      label={t("Settings for {{agent}}", { agent: item.name })}
      open={open === item.id}
      onClick={() => toggle(item.id)}
    />
  );
  const row = (item: AgentItem) => {
    const quotas = snapshot.quotas.filter(
      (quota) => vendorKey(quota.vendor) === vendorKey(item.id),
    );
    const issue = issues.find((one) => one.agent === item.id);
    // Set for this agent alone: said on its row, and a click shows where.
    const apart = setApart(snapshot, item) && (
      <button
        type="button"
        className="settings-tag agents-row-apart"
        onClick={() => setOpen(item.id)}
      >
        {t("Own setting")}
      </button>
    );
    return (
      <Row
        key={item.id}
        icon={<AgentLogo source={item.id} size={18} />}
        title={name(item, apart)}
        muted={!item.enabled}
        subtitle={clientsLine(t, item)}
        detail={
          issue && (
            <span className="agents-row-issue">
              {issueWords(t, issue, item.name)[0]}
            </span>
          )
        }
        below={expanded(item)}
      >
        {item.enabled && <RowValue>{quotaLine(quotas)}</RowValue>}
        <Switch
          aria-label={t("Enable {{agent}}", { agent: item.name })}
          checked={item.enabled}
          disabled={pending}
          onCheckedChange={(value) => enable(item, value)}
        />
        {arrow(item)}
      </Row>
    );
  };
  // Those Agent HUD talks to come first; each keeps the runtime's order.
  const installed = [
    ...items.filter((item) => item.standing === "talks"),
    ...items.filter((item) => item.standing === "readOnly"),
  ];
  const missing = items.filter((item) => item.standing === "missing");
  return (
    <div className="agents-groups" data-guide="agents-list">
      <Section
        title={t("Installed")}
        action={
          <>
            <RowValue>
              {t("{{count}} found", { count: installed.length })}
            </RowValue>
            <button
              type="button"
              className="settings-link"
              disabled={found.checking}
              onClick={() => void found.recheck()}
            >
              {t("Check again")}
            </button>
          </>
        }
      >
        {installed.map(row)}
      </Section>
      {missing.length > 0 && (
        <div className="agents-absent">
          <Section title={t("Not installed")}>
            {missing.map((item) => {
              const settable = item.clients.some((one) => one.pathSettable);
              return (
                <Row
                  key={item.id}
                  icon={<AgentLogo source={item.id} size={18} />}
                  title={settable ? name(item) : item.name}
                  below={expanded(item)}
                >
                  {settable && arrow(item)}
                </Row>
              );
            })}
          </Section>
        </div>
      )}
    </div>
  );
}
