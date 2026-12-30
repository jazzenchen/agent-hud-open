import { useCallback, useEffect, useRef, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useT } from "@agent-hud/ui/format-context";
import {
  MoreRows,
  Notice,
  Pill,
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
type Agent = (Claude & { id: string }) | (Manual & { example: string });
type Change = Claude | Manual | { id: string; remove: true };

type BridgeCapabilities = {
  send?: boolean;
  start?: boolean;
  interrupt?: boolean;
  focus?: boolean;
  quota?: boolean;
};

type DiscoveredBridge = {
  agentId: string;
  name: string;
  icon?: string | null;
  browser?: string | null;
  extensionId?: string | null;
  version?: number;
  capabilities?: BridgeCapabilities;
  connected: boolean;
  enabled: boolean;
  lastSeenAt?: number;
};

const SAFE_ICON_DATA_URL = /^data:image\/(?:png|webp);base64,[A-Za-z0-9+/=]+$/i;

function AgentIcon({
  name,
  icon,
}: {
  name: string;
  icon?: string | null;
}) {
  if (icon && SAFE_ICON_DATA_URL.test(icon)) {
    return (
      <img
        src={icon}
        alt=""
        style={{
          width: 20,
          height: 20,
          borderRadius: 5,
          objectFit: "cover",
          display: "block",
        }}
      />
    );
  }
  const initial = Array.from(name.trim())[0]?.toUpperCase() ?? "A";
  return (
    <span
      aria-hidden="true"
      style={{
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        width: 20,
        height: 20,
        borderRadius: 5,
        fontSize: 11,
        fontWeight: 600,
        background: "var(--muted)",
        color: "var(--foreground)",
      }}
    >
      {initial}
    </span>
  );
}

type LocalAgentPlugin = {
  agentId: string;
  name: string;
  version?: string | null;
  icon?: string | null;
  folder: string;
  directory?: string;
  command: string;
  enabled: boolean;
  running: boolean;
  connected: boolean;
  userAdded?: boolean;
  lastError?: string | null;
};

type PickedAgentDir = {
  directory: string;
  name: string;
  icon: string | null;
  command: string | null;
  manifestId?: string | null;
};

function executableDefaultName(filePath: string): string {
  const base =
    filePath
      .replace(/[\\/]+$/, "")
      .split(/[\\/]/)
      .pop() ?? "";
  return base.replace(/\.(?:exe|cmd|bat|sh|mjs|cjs|js|py)$/i, "").trim();
}

type BridgeStatus = {
  bridges: DiscoveredBridge[];
  localAgents: LocalAgentPlugin[];
  allowedExtensionIds: string[];
  officialExtensionIds?: string[];
};

function parseBridgeStatus(value: unknown): BridgeStatus | null {
  if (!value || typeof value !== "object") return null;
  const record = value as Record<string, unknown>;
  if (!Array.isArray(record.bridges)) return null;
  return {
    bridges: record.bridges as DiscoveredBridge[],
    localAgents: Array.isArray(record.localAgents)
      ? (record.localAgents as LocalAgentPlugin[])
      : [],
    allowedExtensionIds: Array.isArray(record.allowedExtensionIds)
      ? record.allowedExtensionIds.filter(
          (item): item is string => typeof item === "string",
        )
      : [],
    officialExtensionIds: Array.isArray(record.officialExtensionIds)
      ? record.officialExtensionIds.filter(
          (item): item is string => typeof item === "string",
        )
      : [],
  };
}

function capabilityLabels(
  t: ReturnType<typeof useT>,
  capabilities?: BridgeCapabilities,
): string[] {
  const labels = [t("Sessions")];
  if (capabilities?.send) labels.push(t("Send"));
  if (capabilities?.start) labels.push(t("New session"));
  if (capabilities?.interrupt) labels.push(t("Interrupt"));
  if (capabilities?.focus) labels.push(t("Focus"));
  if (capabilities?.quota) labels.push(t("Quota"));
  return labels;
}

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
  const [bridgeStatus, setBridgeStatus] = useState<BridgeStatus | null>(null);
  const [bridgeBusy, setBridgeBusy] = useState(false);
  const [bridgeError, setBridgeError] = useState("");
  const [extensionIdInput, setExtensionIdInput] = useState("");
  const [pendingLocalAgent, setPendingLocalAgent] =
    useState<PickedAgentDir | null>(null);

  const loadBridges = useCallback(
    async (silent = false, refresh = false) => {
      if (!silent) {
        setBridgeBusy(true);
        setBridgeError("");
      }
      try {
        const result = await action("custom_bridge", {
          action: refresh ? "refresh" : "status",
        });
        const parsed = parseBridgeStatus(result);
        if (parsed) setBridgeStatus(parsed);
      } catch (e) {
        if (!silent) {
          setBridgeError(e instanceof Error ? e.message : String(e));
        }
      } finally {
        if (!silent) setBridgeBusy(false);
      }
    },
    [action],
  );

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
  useEffect(() => {
    if (!isTauri()) return;
    const subscription = listen("custom-bridge:changed", () => {
      void loadBridges(true);
    });
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, [loadBridges]);

  async function toggleAgentPlugin(
    agentId: string,
    agentName: string,
    icon: string | null | undefined,
    enabled: boolean,
  ) {
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const change: Change = enabled
        ? { id: agentId, remove: true }
        : {
            id: agentId,
            name: agentName,
            ...(icon ? { icon } : {}),
          };
      const rows = await action("custom_agents", { change });
      if (Array.isArray(rows)) setAgents(rows);
      await loadBridges(true);
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function allowExtensionId() {
    const normalized = extensionIdInput.trim().toLowerCase();
    if (!/^[a-p]{32}$/.test(normalized)) return;
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_bridge", {
        action: "allow_extension_id",
        extensionId: normalized,
      });
      const parsed = parseBridgeStatus(result);
      if (parsed) {
        setBridgeStatus(parsed);
      } else {
        await loadBridges(true);
      }
      setExtensionIdInput("");
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function removeExtensionId(extensionId: string) {
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_bridge", {
        action: "remove_extension_id",
        extensionId,
      });
      const parsed = parseBridgeStatus(result);
      if (parsed) {
        setBridgeStatus(parsed);
      } else {
        await loadBridges(true);
      }
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function pickLocalAgentDir() {
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_agents", { pick: "agent_dir" });
      if (result && typeof result === "object") {
        const record = result as Record<string, unknown>;
        if (typeof record.directory === "string" && record.directory) {
          const pickedName =
            typeof record.name === "string" && record.name.trim()
              ? record.name.trim()
              : executableDefaultName(record.directory);
          setPendingLocalAgent({
            directory: record.directory,
            name: pickedName,
            icon:
              typeof record.icon === "string" && record.icon
                ? record.icon
                : null,
            command:
              typeof record.command === "string" && record.command
                ? record.command
                : null,
            manifestId:
              typeof record.manifestId === "string" ? record.manifestId : null,
          });
        }
      }
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function pickPendingLocalAgentIcon() {
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_agents", { pick: "icon" });
      if (typeof result === "string" && result) {
        setPendingLocalAgent((prev) =>
          prev ? { ...prev, icon: result } : prev,
        );
      }
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function addLocalAgent() {
    if (!pendingLocalAgent) return;
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_bridge", {
        action: "add_local_agent",
        directory: pendingLocalAgent.directory,
        ...(pendingLocalAgent.name.trim()
          ? { name: pendingLocalAgent.name.trim() }
          : {}),
        ...(pendingLocalAgent.icon ? { icon: pendingLocalAgent.icon } : {}),
      });
      const parsed = parseBridgeStatus(result);
      if (parsed) {
        setBridgeStatus(parsed);
      } else {
        await loadBridges(true);
      }
      setPendingLocalAgent(null);
      void load();
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

  async function removeLocalAgent(agentId: string) {
    setBridgeBusy(true);
    setBridgeError("");
    try {
      const result = await action("custom_bridge", {
        action: "remove_local_agent",
        agentId,
      });
      const parsed = parseBridgeStatus(result);
      if (parsed) {
        setBridgeStatus(parsed);
      } else {
        await loadBridges(true);
      }
      void load();
    } catch (e) {
      setBridgeError(e instanceof Error ? e.message : String(e));
    } finally {
      setBridgeBusy(false);
    }
  }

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
  const normalizedExtensionId = extensionIdInput.trim().toLowerCase();
  const extensionIdValid =
    /^[a-p]{32}$/.test(normalizedExtensionId) &&
    !(bridgeStatus?.allowedExtensionIds ?? []).includes(
      normalizedExtensionId,
    ) &&
    !(bridgeStatus?.officialExtensionIds ?? []).includes(normalizedExtensionId);
  const localAgentIds = new Set(
    (bridgeStatus?.localAgents ?? []).map((agent) => agent.agentId),
  );
  const bridgeById = new Map(
    (bridgeStatus?.bridges ?? []).map((bridge) => [bridge.agentId, bridge]),
  );
  const externalBridges = (bridgeStatus?.bridges ?? []).filter(
    (bridge) => !localAgentIds.has(bridge.agentId),
  );
  const discoveredIds = new Set([
    ...localAgentIds,
    ...externalBridges.map((bridge) => bridge.agentId),
  ]);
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
                    <SmallButton disabled={busy} onClick={() => setRemoving("")}>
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
              <SmallButton
                disabled={busy}
                onClick={() => void choose("icon")}
              >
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
      {bridgeStatus !== null && (
        <Section
          title={t("Agent plugins")}
          subtitle={t(
            "Browser extensions and local agent plugins in ~/.agent-hud/agents/ appear here automatically.",
          )}
          action={
            <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <SmallButton
                disabled={busy || bridgeBusy}
                onClick={() => void pickLocalAgentDir()}
              >
                {t("Add local Agent…")}
              </SmallButton>
              <SmallButton
                disabled={busy || bridgeBusy}
                onClick={() => void loadBridges(false, true)}
              >
                {t("Refresh")}
              </SmallButton>
            </div>
          }
        >
          {pendingLocalAgent && (
            <>
              <Row
                title={t("New local Agent")}
                icon={
                  <AgentIcon
                    name={pendingLocalAgent.name || "A"}
                    icon={pendingLocalAgent.icon}
                  />
                }
                subtitle={
                  <code className="configuration-text">
                    {pendingLocalAgent.directory}
                  </code>
                }
                detail={
                  pendingLocalAgent.command ? (
                    <code className="configuration-text">
                      {pendingLocalAgent.command}
                    </code>
                  ) : (
                    t("No agent.json found in this folder.")
                  )
                }
              >
                {pendingLocalAgent.icon && (
                  <SmallButton
                    disabled={busy || bridgeBusy}
                    onClick={() =>
                      setPendingLocalAgent((prev) =>
                        prev ? { ...prev, icon: null } : prev,
                      )
                    }
                  >
                    {t("Clear")}
                  </SmallButton>
                )}
                <SmallButton
                  disabled={busy || bridgeBusy}
                  onClick={() => void pickPendingLocalAgentIcon()}
                >
                  {t("Choose icon")}
                </SmallButton>
              </Row>
              <FieldRow
                label={t("Display name")}
                hint={t(
                  "Agent ID is generated automatically when you enable it.",
                )}
                value={pendingLocalAgent.name}
                change={(next) =>
                  setPendingLocalAgent((prev) =>
                    prev ? { ...prev, name: next } : prev,
                  )
                }
                disabled={busy || bridgeBusy}
              />
              <Row title="">
                <SmallButton
                  disabled={busy || bridgeBusy}
                  onClick={() => setPendingLocalAgent(null)}
                >
                  {t("Cancel")}
                </SmallButton>
                <SmallButton
                  variant="default"
                  disabled={
                    busy || bridgeBusy || !pendingLocalAgent.name.trim()
                  }
                  onClick={() => void addLocalAgent()}
                >
                  {t("Add & Enable")}
                </SmallButton>
              </Row>
            </>
          )}
          {externalBridges.length === 0 &&
          bridgeStatus.localAgents.length === 0 &&
          !pendingLocalAgent ? (
            <Row
              muted
              title={t("No agent plugins detected yet")}
              subtitle={t(
                "Load a browser extension in Chrome or place an agent plugin in ~/.agent-hud/agents/ to enable it with one click.",
              )}
            />
          ) : (
            <>
              {externalBridges.map((bridge) => {
                const caps = capabilityLabels(t, bridge.capabilities);
                return (
                  <Row
                    key={bridge.agentId}
                    title={bridge.name}
                    icon={<AgentIcon name={bridge.name} icon={bridge.icon} />}
                    tag={bridge.browser || undefined}
                    subtitle={
                      <code className="configuration-text">
                        {bridge.agentId}
                      </code>
                    }
                    detail={
                      <div
                        style={{
                          display: "flex",
                          flexWrap: "wrap",
                          gap: 4,
                          marginTop: 2,
                        }}
                      >
                        {caps.map((cap) => (
                          <span key={cap} className="settings-tag">
                            {cap}
                          </span>
                        ))}
                      </div>
                    }
                  >
                    {bridge.enabled ? (
                      <>
                        <Pill
                          tone={bridge.connected ? "green" : "gray"}
                          dot={bridge.connected}
                        >
                          {bridge.connected ? t("Connected") : t("Offline")}
                        </Pill>
                        <SmallButton
                          disabled={busy || bridgeBusy}
                          onClick={() =>
                            void toggleAgentPlugin(
                              bridge.agentId,
                              bridge.name,
                              bridge.icon,
                              true,
                            )
                          }
                        >
                          {t("Disable")}
                        </SmallButton>
                      </>
                    ) : (
                      <>
                        <Pill
                          tone={bridge.connected ? "blue" : "gray"}
                          dot={bridge.connected}
                        >
                          {bridge.connected ? t("Online") : t("Offline")}
                        </Pill>
                        <SmallButton
                          variant="default"
                          disabled={busy || bridgeBusy}
                          onClick={() =>
                            void toggleAgentPlugin(
                              bridge.agentId,
                              bridge.name,
                              bridge.icon,
                              false,
                            )
                          }
                        >
                          {t("Enable")}
                        </SmallButton>
                      </>
                    )}
                  </Row>
                );
              })}
              {bridgeStatus.localAgents.map((agent) => {
                const liveBridge = bridgeById.get(agent.agentId);
                const effectiveIcon = agent.icon ?? liveBridge?.icon;
                const caps = liveBridge
                  ? capabilityLabels(t, liveBridge.capabilities)
                  : null;
                const statusPill = agent.connected ? (
                  <Pill tone="green" dot>
                    {t("Connected")}
                  </Pill>
                ) : agent.running ? (
                  <Pill tone="blue" dot>
                    {t("Running")}
                  </Pill>
                ) : (
                  <Pill tone={agent.lastError ? "red" : "gray"}>
                    {t("Stopped")}
                  </Pill>
                );
                return (
                  <Row
                    key={agent.agentId}
                    title={agent.name}
                    icon={<AgentIcon name={agent.name} icon={effectiveIcon} />}
                    tag={t("Local")}
                    subtitle={
                      <code className="configuration-text">
                        {agent.agentId}
                      </code>
                    }
                    detail={
                      <>
                        <code className="configuration-text">
                          {agent.directory ||
                            `~/.agent-hud/agents/${agent.folder}`}
                        </code>
                        {caps && (
                          <div
                            style={{
                              display: "flex",
                              flexWrap: "wrap",
                              gap: 4,
                              marginTop: 4,
                            }}
                          >
                            {caps.map((cap) => (
                              <span key={cap} className="settings-tag">
                                {cap}
                              </span>
                            ))}
                          </div>
                        )}
                        {agent.lastError && (
                          <div
                            style={{
                              color: "var(--destructive)",
                              marginTop: 4,
                            }}
                          >
                            {agent.lastError}
                          </div>
                        )}
                      </>
                    }
                  >
                    {statusPill}
                    <SmallButton
                      variant={agent.enabled ? "outline" : "default"}
                      disabled={busy || bridgeBusy}
                      onClick={() =>
                        void toggleAgentPlugin(
                          agent.agentId,
                          agent.name,
                          effectiveIcon,
                          agent.enabled,
                        )
                      }
                    >
                      {agent.enabled ? t("Disable") : t("Enable")}
                    </SmallButton>
                    {agent.userAdded && (
                      <SmallButton
                        disabled={busy || bridgeBusy}
                        onClick={() => void removeLocalAgent(agent.agentId)}
                      >
                        {t("Remove")}
                      </SmallButton>
                    )}
                  </Row>
                );
              })}
            </>
          )}
          {bridgeError && <Notice tone="error">{bridgeError}</Notice>}
          <MoreRows label={t("Allow custom extension ID")}>
            {bridgeStatus.allowedExtensionIds.map((extId) => (
              <Row
                key={extId}
                title={<code className="configuration-text">{extId}</code>}
                subtitle={t("Allowed third-party Chrome extension")}
              >
                <SmallButton
                  disabled={busy || bridgeBusy}
                  onClick={() => void removeExtensionId(extId)}
                >
                  {t("Remove")}
                </SmallButton>
              </Row>
            ))}
            <Row
              title={t("Extension ID")}
              subtitle={t(
                "32 lowercase letters (a–p) from chrome://extensions for third-party extensions.",
              )}
            >
              <TextInput
                label={t("Extension ID")}
                disabled={busy || bridgeBusy}
                value={extensionIdInput}
                change={setExtensionIdInput}
                placeholder="abcdefghijklmnopqrstuvwxyzabcdef"
                width="min(240px, 32vw)"
                onKeyDown={(event) => {
                  if (
                    event.key === "Enter" &&
                    extensionIdValid &&
                    !busy &&
                    !bridgeBusy
                  ) {
                    void allowExtensionId();
                  }
                }}
              />
              <SmallButton
                variant="default"
                disabled={busy || bridgeBusy || !extensionIdValid}
                onClick={() => void allowExtensionId()}
              >
                {t("Allow")}
              </SmallButton>
            </Row>
          </MoreRows>
        </Section>
      )}
    </>
  );
}
