import { useEffect, useRef, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import {
  Notice,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { FieldRow, TextInput } from "./SettingsFields";
import { SmallButton, LinkButton } from "./SettingsControls";

type Claude = {
  format: "claude";
  name: string;
  executable: string;
  directory: string;
  icon?: string | null;
};
type Manual = { id: string; name: string; icon?: string | null };
export type Agent = (Claude & { id: string }) | (Manual & { example: string });
export type Change = Claude | Manual | { id: string; remove: true };

import { AgentIcon } from "./CustomAgentIcon";
import { useAgentPlugins, executableDefaultName } from "./useAgentPlugins";
import { AgentPluginsSection } from "./AgentPluginsSection";

export function CustomAgents({
  action,
  nativePicker,
  reveal,
}: Pick<SettingsPaneProps, "action"> & {
  nativePicker: boolean;
  reveal?: boolean;
}) {
  const heading = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (reveal) heading.current?.scrollIntoView({ block: "start" });
  }, [reveal]);
  const t = useT();
  const [agents, setAgents] = useState<Agent[]>([]);
  const [manual, setManual] = useState(false);
  const [id, setId] = useState("");
  const [name, setName] = useState("");
  const [icon, setIcon] = useState<string | null>(null);
  const [executable, setExecutable] = useState("");
  const [directory, setDirectory] = useState("");
  const [busy, setBusy] = useState(true);
  const [removing, setRemoving] = useState("");
  const [error, setError] = useState("");
  const plugins = useAgentPlugins(action, setAgents, load);
  const { discoveredIds, loadBridges } = plugins;
  async function load(change?: Change) {
    setBusy(true);
    setError("");
    try {
      const rows = await action("custom_agents", change ? { change } : {});
      if (!Array.isArray(rows)) throw Error("custom_agents");
      setAgents(rows);
      setRemoving("");
      if (change && "name" in change) {
        setName("");
        setId("");
        setIcon(null);
        setExecutable("");
        setDirectory("");
        setManual(false);
      }
      if (change) {
        void loadBridges(true);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    void load();
    void loadBridges(true);
  }, []);
  async function choose(pick: "directory" | "executable" | "icon") {
    setBusy(true);
    setError("");
    try {
      const result = await action("custom_agents", { pick });
      if (typeof result === "string" && result) {
        if (pick === "directory") {
          setDirectory(result);
        } else if (pick === "executable") {
          setExecutable(result);
          setName((current) =>
            current.trim() ? current : executableDefaultName(result),
          );
        } else {
          setIcon(result);
        }
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  const valid =
    name.trim() &&
    Array.from(name.trim()).length <= 80 &&
    (manual
      ? /^custom-[a-z0-9]+(-[a-z0-9]+)*$/.test(id) &&
        id.length <= 63 &&
        !agents.some((a) => a.id === id)
      : executable.trim() && directory.trim());
  const listedAgents = agents.filter((agent) => !discoveredIds.has(agent.id));
  const pathRow = (kind: "directory" | "executable") => {
    const folder = kind === "directory";
    const label = folder ? t("Configuration directory") : t("Agent executable");
    return (
      <Row title={label}>
        <TextInput
          label={label}
          disabled={busy}
          value={folder ? directory : executable}
          change={folder ? setDirectory : setExecutable}
          placeholder={folder ? "/path/to/.myagent" : "/path/to/myagent"}
          width="min(220px, 28vw)"
        />
        {nativePicker && (
          <SmallButton disabled={busy} onClick={() => void choose(kind)}>
            {folder ? t("Choose folder") : t("Choose file")}
          </SmallButton>
        )}
      </Row>
    );
  };
  return (
    <>
      <Section
        title={<span ref={heading}>{t("Custom agents")}</span>}
        subtitle={
          manual
            ? t(
                "Manual setup. Register the agent, then configure it to send one JSON event per command via stdin.",
              )
            : t(
                "For Claude Code compatible agents, choose the executable and a separate configuration directory.",
              )
        }
      >
        {listedAgents.map((a) => {
          const remove = () => void load({ id: a.id, remove: true });
          if ("directory" in a && removing === a.id)
            return (
              <Notice
                key={a.id}
                tone="warning"
                action={
                  <>
                    <SmallButton
                      disabled={busy}
                      onClick={() => setRemoving("")}
                    >
                      {t("Cancel")}
                    </SmallButton>
                    <SmallButton
                      variant="destructive"
                      disabled={busy}
                      onClick={remove}
                    >
                      {t("Remove")}
                    </SmallButton>
                  </>
                }
              >
                <strong>{a.name}</strong>
                <div>
                  {t(
                    "Remove this registration and its hooks from settings.json?",
                  )}
                </div>
              </Notice>
            );
          return (
            <Row
              key={a.id}
              title={a.name}
              icon={<AgentIcon name={a.name} icon={a.icon} />}
              subtitle={
                <code className="configuration-text">
                  {"directory" in a ? a.executable : `agent-hud hook ${a.id}`}
                </code>
              }
              detail={
                "directory" in a ? (
                  <code className="configuration-text">
                    {a.directory}/settings.json
                  </code>
                ) : (
                  <details>
                    <summary>{t("Terminal example")}</summary>
                    <code className="configuration-text">{a.example}</code>
                  </details>
                )
              }
            >
              <SmallButton
                disabled={busy || !!removing}
                onClick={() =>
                  "directory" in a ? setRemoving(a.id) : remove()
                }
              >
                {t("Remove")}
              </SmallButton>
            </Row>
          );
        })}
        <FieldRow
          label={t("Name")}
          value={name}
          change={setName}
          disabled={busy}
        />
        {manual ? (
          <FieldRow
            label={t("Agent ID")}
            hint={t(
              "Use custom- followed by lowercase letters, numbers or hyphens.",
            )}
            value={id}
            placeholder="custom-demo"
            change={setId}
            disabled={busy}
          />
        ) : (
          <>
            {pathRow("executable")}
            {pathRow("directory")}
            <Row
              title={t("Icon")}
              subtitle={t("Optional PNG or WebP icon (up to 48 KiB).")}
              icon={<AgentIcon name={name || executable || "A"} icon={icon} />}
            >
              {icon && (
                <SmallButton disabled={busy} onClick={() => setIcon(null)}>
                  {t("Clear")}
                </SmallButton>
              )}
              <SmallButton disabled={busy} onClick={() => void choose("icon")}>
                {t("Choose icon")}
              </SmallButton>
            </Row>
          </>
        )}
        {error && <Notice tone="error">{error}</Notice>}
        <Row
          title={
            <LinkButton
              disabled={busy}
              onClick={() => {
                setManual(!manual);
                setError("");
              }}
            >
              {manual ? t("Back") : t("Advanced · Manual setup")}
            </LinkButton>
          }
          subtitle={
            !manual &&
            directory && (
              <code className="configuration-text">
                {directory.replace(/[\\/]+$/, "")}/settings.json
              </code>
            )
          }
        >
          <SmallButton
            variant="default"
            disabled={busy || !valid || !!removing}
            onClick={() =>
              void load(
                manual
                  ? { name: name.trim(), id }
                  : {
                      name: name.trim(),
                      format: "claude",
                      directory,
                      executable,
                      ...(icon ? { icon } : {}),
                    },
              )
            }
          >
            {manual ? t("Add") : t("Install hooks")}
          </SmallButton>
        </Row>
      </Section>
      <AgentPluginsSection plugins={plugins} busy={busy} />
    </>
  );
}
