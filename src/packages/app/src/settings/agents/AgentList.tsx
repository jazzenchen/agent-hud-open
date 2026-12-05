/* The agents, one row each whatever their clients: which of its apps are
 * on this computer, its quota in a line, its switch, and the way to its own
 * page. They are grouped by what Agent HUD can do with them here: talk to
 * them, only read them, or nothing, since none of their apps was found. The
 * last group is folded, and each of its rows opens a place to set a path. */
import type { ReactNode } from "react";
import { vendorKey } from "@agent-hud/hud/model";
import type { Snapshot } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import type { Translate } from "@agent-hud/ui/format";
import { AgentLogo } from "../AgentLogo";
import { OpenButton } from "../SettingsControls";
import {
  Collapsible,
  Pill,
  Row,
  RowValue,
  Section,
} from "../SettingsPrimitives";
import { quotaLine, type AgentClient, type AgentItem } from "./agent-rows";
import { ClientLine } from "./ClientLine";
import type { SavePath } from "./ClientPath";

/** A client's kind in a word, as an agent's row lists the ones here. */
export function kindName(t: Translate, client: AgentClient) {
  return client.kind === "desktop"
    ? t("Desktop app")
    : client.kind === "ide"
      ? t("IDE")
      : t("Command line");
}

/** The line under an agent's name: the clients found here, the desktop
 * app's own copy of a command line marked as such. */
function clientsLine(t: Translate, item: AgentItem, read: boolean) {
  const here = item.clients.filter((client) => client.here);
  if (!here.length)
    return read ? t("No app found here. Its quota is still read") : undefined;
  return here
    .map((client) =>
      client.install?.source === "app" && client.kind === "cli"
        ? t("{{kind}} (from the desktop app)", { kind: kindName(t, client) })
        : kindName(t, client),
    )
    .join(" · ");
}

export function AgentList({
  t,
  snapshot,
  items,
  pending,
  enable,
  select,
  save,
  action,
}: {
  t: Translate;
  snapshot: Snapshot;
  items: AgentItem[];
  pending: boolean;
  enable: (item: AgentItem, value: boolean) => void;
  select: (id: string) => void;
  save: SavePath;
  /** What sits at the first group's heading: Check again. */
  action?: ReactNode;
}) {
  const of = (standing: AgentItem["standing"]) =>
    items.filter((item) => item.standing === standing);
  const row = (item: AgentItem) => {
    const quotas = snapshot.quotas.filter(
      (quota) => vendorKey(quota.vendor) === vendorKey(item.id),
    );
    const all = t("All settings for {{agent}}", { agent: item.name });
    return (
      <Row
        key={item.id}
        icon={<AgentLogo source={item.id} size={18} />}
        title={item.name}
        tag={item.turnEndOnly ? t("Delivered when a turn ends") : undefined}
        muted={!item.enabled}
        subtitle={clientsLine(t, item, item.standing === "readOnly")}
      >
        {item.enabled && <RowValue>{quotaLine(quotas)}</RowValue>}
        <Switch
          aria-label={t("Enable {{agent}}", { agent: item.name })}
          checked={item.enabled}
          disabled={pending}
          onCheckedChange={(value) => enable(item, value)}
        />
        <OpenButton label={all} onClick={() => select(item.id)} />
      </Row>
    );
  };
  const groups: [AgentItem["standing"], string, string][] = [
    ["talks", t("Can talk"), t("Messages, new sessions and approvals")],
    ["readOnly", t("Read only"), t("Quota, sessions and usage. No messages")],
  ];
  const missing = of("missing");
  const first = groups.find(([standing]) => of(standing).length)?.[0];
  return (
    <div className="agents-groups" data-guide="agents-list">
      {groups.map(([standing, title, hint]) => {
        const rows = of(standing);
        if (!rows.length) return null;
        return (
          <Section
            key={standing}
            title={`${title} · ${rows.length}`}
            subtitle={hint}
            action={standing === first ? action : undefined}
          >
            {rows.map(row)}
          </Section>
        );
      })}
      {missing.length > 0 && (
        <Collapsible
          title={t("Not found on this computer")}
          subtitle={missing
            .slice(0, 6)
            .map((item) => item.name)
            .join(", ")}
          summary={missing.length}
        >
          {missing.map((item) => (
            <MissingAgent
              key={item.id}
              t={t}
              item={item}
              pending={pending}
              save={save}
              select={select}
            />
          ))}
        </Collapsible>
      )}
    </div>
  );
}

/** An agent none of whose apps was found: each app on a line of its own,
 * with the place to set its path, so one installed somewhere unusual is
 * found without leaving the list. */
function MissingAgent({
  t,
  item,
  pending,
  save,
  select,
}: {
  t: Translate;
  item: AgentItem;
  pending: boolean;
  save: SavePath;
  select: (id: string) => void;
}) {
  const open = (
    <OpenButton
      label={t("All settings for {{agent}}", { agent: item.name })}
      onClick={() => select(item.id)}
    />
  );
  const logo = <AgentLogo source={item.id} size={18} />;
  const settable = item.clients.filter((client) => client.pathSettable);
  if (!settable.length)
    return (
      <Row icon={logo} title={item.name} muted>
        <Pill>{t("Not found")}</Pill>
        {open}
      </Row>
    );
  return (
    <>
      {settable.map((client, index) => (
        <ClientLine
          key={`${client.id}:${client.kind}`}
          t={t}
          client={client}
          title={
            settable.length > 1 || client.name !== item.name
              ? `${item.name} · ${kindName(t, client)}`
              : item.name
          }
          icon={logo}
          pending={pending}
          save={save}
        >
          {index === 0 ? open : <span className="agents-open-gap" />}
        </ClientLine>
      ))}
    </>
  );
}
