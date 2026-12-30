import { ChevronRight } from "lucide-react";
import { AgentLogo } from "./AgentLogo";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useT } from "@agent-hud/ui/format-context";
import { SmallButton } from "./SettingsControls";
import {
  Notice,
  Page,
  Pill,
  Row,
  Section,
  type PillTone,
  type SettingsPaneProps,
} from "./SettingsPrimitives";

type Item = {
  kind:
    | "hooks"
    | "observer"
    | "plugin"
    | "remote"
    | "tools"
    | "skill"
    | "statusLine";
  path?: string;
  label?: string;
  present?: boolean;
  stale?: boolean;
  disabled?: boolean;
  shared?: boolean;
  content?: string;
  error?: string;
};
type Agent = {
  id: string;
  name: string;
  here: boolean;
  active: boolean;
  paused: boolean;
  items: Item[];
  pending?: boolean;
};
type Change = {
  action: "repair" | "restore";
  agents: Agent[];
  batch?: boolean;
};
type LocalAgent = Pick<Agent, "id" | "name" | "here">;

async function inspect(
  publish: (rows: Agent[]) => void,
  current: () => boolean,
) {
  const list = await invoke<LocalAgent[]>("native_launch_check", {
    action: "inventory",
  });
  const rows: Agent[] = list.map((a) => ({
    ...a,
    active: false,
    paused: false,
    items: [],
    pending: true,
  }));
  const show = (a: Agent) => a.here || a.paused || hasChanges(a);
  const visible = () => rows.filter(show);
  if (current()) publish(visible());
  // Check local clients first. Also find integrations left after an uninstall.
  const queue = [...rows.filter((a) => a.here), ...rows.filter((a) => !a.here)];
  async function worker() {
    while (current()) {
      const agent = queue.shift();
      if (!agent) return;
      let detail: Pick<Agent, "active" | "paused" | "items">;
      try {
        detail = await invoke("native_launch_check", {
          action: "inspect",
          brand: agent.id,
        });
      } catch (e) {
        detail = {
          active: false,
          paused: false,
          items: [{ kind: "hooks", error: String(e) }],
        };
      }
      const result = { ...agent, ...detail, pending: false };
      rows[rows.indexOf(agent)] = result;
      if (current() && show(result)) publish(visible());
    }
  }
  await Promise.all(Array.from({ length: 3 }, worker));
  return rows;
}
const needsRepair = (i: Item) =>
  !i.disabled && !i.error && (!i.present || i.stale);
const needsAttention = (a: Agent) =>
  a.items.some((i) => i.error) ||
  (a.active && !a.paused && a.items.some(needsRepair));
const hasChanges = (a: Agent) => a.items.some((i) => i.present);

export function HooksSettings({ snapshot, action }: SettingsPaneProps) {
  const t = useT();
  const [rows, setRows] = useState<Agent[]>([]);
  const generation = useRef(0);
  const [busy, setBusy] = useState(true);
  const [writing, setWriting] = useState(false);
  const [confirm, setConfirm] = useState<Change | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [expanded, setExpanded] = useState<string[]>([]);
  const names = {
    hooks: "Hooks",
    remote: t("Remote hooks"),
    observer: t("Agent HUD observer"),
    plugin: t("Agent HUD plugin"),
    tools: "MCP · agent-hud",
    skill: "Skill · customize-agent-hud",
    statusLine: "Antigravity CLI · statusLine",
  };
  const paths = snapshot.settings.antigravityCliSettings ?? [];
  const listed =
    paths.length && !rows.some((a) => a.id === "antigravity")
      ? [
          ...rows,
          {
            id: "antigravity",
            name: "Antigravity",
            active: false,
            here: false,
            paused: false,
            items: [],
          },
        ]
      : rows;
  const agents = listed.map((a) =>
    a.id === "antigravity"
      ? {
          ...a,
          items: [
            ...a.items,
            ...paths.map((path): Item => ({
              path,
              kind: "statusLine",
              present: true,
            })),
          ],
        }
      : a,
  );
  const damaged = agents.filter(
    (a) => a.here && a.active && !a.paused && a.items.some(needsRepair),
  );
  const attention = agents.filter(needsAttention).length;
  const installed = agents.filter(hasChanges);
  useEffect(() => {
    void run();
    return () => {
      generation.current++;
    };
  }, []);

  async function run(change?: Change) {
    const id = ++generation.current;
    const current = () => generation.current === id;
    setWriting(!!change);
    setBusy(true);
    setConfirm(null);
    setError("");
    setNotice("");
    const errors: string[] = [];
    const steps = new Set<string>();
    for (const a of change?.agents ?? []) {
      try {
        const message = await invoke<string | null>("native_launch_check", {
          action: change?.action,
          brand: a.id,
        });
        if (change?.action === "repair" && message) steps.add(message);
        if (
          change?.action === "restore" &&
          a.id === "antigravity" &&
          paths.length
        )
          await action("set_setting", {
            key: "antigravityCliSettings",
            value: [],
          });
      } catch (e) {
        errors.push(a.name + " · " + String(e));
      }
    }
    try {
      const data = await inspect(setRows, current);
      if (!current()) return;
      if (change) {
        for (const a of data.filter((a) =>
          change.agents.some((b) => a.id === b.id),
        )) {
          if (
            a.items.some((i) => i.error) ||
            (change.action === "restore"
              ? hasChanges(a)
              : a.items.some(needsRepair))
          )
            errors.push(
              a.name + " · " + t("Some changes still need attention."),
            );
        }
        if (!errors.length)
          steps.add(t("Restart active agent sessions to apply the changes."));
      }
    } catch (e) {
      if (!current()) return;
      setRows([]);
      errors.push(String(e));
    }
    setError(errors.join("\n"));
    setNotice([...steps].join("\n"));
    setBusy(false);
    setWriting(false);
  }
  const locked = writing || !!confirm;
  const ask = (change: Change) => {
    setConfirm(change);
    setError("");
    setNotice("");
  };
  const repairLabel = (agent: Agent) =>
    agent.paused ? t("Resume") : t("Repair");
  const confirmation = confirm && (
    <Notice
      tone="warning"
      action={
        <>
          <SmallButton onClick={() => setConfirm(null)}>
            {t("Cancel")}
          </SmallButton>
          <SmallButton
            variant={confirm.action === "restore" ? "destructive" : "default"}
            onClick={() => void run(confirm)}
          >
            {confirm.action === "repair"
              ? confirm.batch
                ? t("Repair all")
                : repairLabel(confirm.agents[0])
              : confirm.batch
                ? t("Remove all integrations")
                : t("Remove integration")}
          </SmallButton>
        </>
      }
    >
      <strong>{confirm.agents.map((a) => a.name).join(", ")}</strong>
      <div>
        {confirm.action === "restore"
          ? t(
              "Remove Agent HUD integrations and pause automatic setup. Approvals, messages and remote controls may stop working. Shared skills still in use will stay.",
            )
          : t(
              "Resume automatic setup and install missing integrations. Your agent may ask you to review its hooks again.",
            )}
      </div>
    </Notice>
  );
  return (
    <Page>
      {error && (
        <Notice tone="error">
          <span className="configuration-text">{error}</span>
        </Notice>
      )}
      {notice && (
        <Notice>
          <span className="configuration-text">{notice}</span>
        </Notice>
      )}
      {!busy && !error && !agents.length && (
        <Notice>{t("No agent configurations found.")}</Notice>
      )}
      <Section
        plain={!agents.length}
        title={
          <>
            <span data-guide="agent-integrations">
              {busy && !agents.length
                ? t("Checking…")
                : t("{{count}} agents", { count: agents.length })}
            </span>
            {attention > 0 && (
              <> · {t("{{count}} need attention", { count: attention })}</>
            )}
          </>
        }
        action={
          <>
            {damaged.length > 0 && (
              <SmallButton
                disabled={locked || busy}
                onClick={() =>
                  ask({ action: "repair", agents: damaged, batch: true })
                }
              >
                {t("Repair all")}
              </SmallButton>
            )}
            <SmallButton disabled={locked || busy} onClick={() => void run()}>
              {busy ? t("Working…") : t("Check configuration")}
            </SmallButton>
          </>
        }
      >
        {confirm?.batch && confirm.action === "repair" && confirmation}
        {agents.map((a) => {
          const open = expanded.includes(a.id);
          const issues = needsAttention(a);
          const selected =
            confirm && !confirm.batch && confirm.agents[0].id === a.id;
          const [status, tone]: [string, PillTone] = a.pending
            ? [t("Checking…"), "gray"]
            : issues
              ? [t("Needs attention"), "orange"]
              : a.paused
                ? [t("Automatic setup paused"), "gray"]
                : !a.here
                  ? [t("Client not detected"), "gray"]
                  : !a.active
                    ? [t("Off"), "gray"]
                    : hasChanges(a)
                      ? [t("Healthy"), "green"]
                      : [t("Not installed"), "gray"];
          const bodyId = "integration-" + a.id;
          return (
            <div
              key={a.id}
              className={`settings-collapsible integration${open ? " is-open" : ""}`}
            >
              <div className="integration-header">
                <button
                  type="button"
                  disabled={a.pending}
                  aria-expanded={open}
                  aria-controls={bodyId}
                  onClick={() => {
                    if (open && selected && confirm.action === "restore")
                      setConfirm(null);
                    setExpanded(
                      open
                        ? expanded.filter((id) => id !== a.id)
                        : [...expanded, a.id],
                    );
                  }}
                >
                  <span aria-hidden="true" className="settings-row-icon">
                    <AgentLogo source={a.id} size={18} />
                  </span>
                  <span>{a.name}</span>
                  <Pill tone={tone} dot>
                    {status}
                  </Pill>
                </button>
                {a.here && (a.paused || (a.active && issues)) && (
                  <SmallButton
                    disabled={locked}
                    onClick={() => ask({ action: "repair", agents: [a] })}
                  >
                    {repairLabel(a)}
                  </SmallButton>
                )}
                <ChevronRight
                  size={14}
                  className="settings-chevron"
                  aria-hidden
                />
              </div>
              {selected && confirm.action === "repair" && confirmation}
              <div
                className="settings-collapsible-body"
                id={bodyId}
                hidden={!open}
              >
                {open &&
                  a.items.map((i, index) => (
                    <Row
                      key={index}
                      title={[names[i.kind], i.label]
                        .filter(Boolean)
                        .join(" · ")}
                      tag={
                        i.error
                          ? t("Needs attention")
                          : i.disabled
                            ? t("Off")
                            : !i.present
                              ? a.paused
                                ? t("Not installed")
                                : t("Missing")
                              : i.stale
                                ? t("Update available")
                                : i.shared
                                  ? t("Shared")
                                  : t("Installed")
                      }
                      subtitle={
                        <span className="configuration-text">{i.path}</span>
                      }
                      detail={
                        i.error ||
                        (i.content && (
                          <details>
                            <summary>{t("View contents")}</summary>
                            <code className="configuration-text">
                              {i.content}
                            </code>
                          </details>
                        ))
                      }
                    />
                  ))}
                {open &&
                  !a.pending &&
                  hasChanges(a) &&
                  (selected && confirm.action === "restore" ? (
                    confirmation
                  ) : (
                    <div className="integration-remove">
                      <SmallButton
                        disabled={locked}
                        onClick={() => ask({ action: "restore", agents: [a] })}
                      >
                        {t("Remove integration")}
                      </SmallButton>
                    </div>
                  ))}
              </div>
            </div>
          );
        })}
      </Section>
      {installed.length > 0 &&
        (confirm?.batch && confirm.action === "restore" ? (
          confirmation
        ) : (
          <div className="integration-footer">
            <SmallButton
              disabled={locked || busy}
              onClick={() =>
                ask({ action: "restore", agents: installed, batch: true })
              }
            >
              {t("Remove all integrations")}
            </SmallButton>
          </div>
        ))}
    </Page>
  );
}
