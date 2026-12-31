import { useT } from "@agent-hud/ui/format-context";
import { MoreRows, Notice, Pill, Row, Section } from "./SettingsPrimitives";
import { FieldRow, TextInput } from "./SettingsFields";
import { SmallButton } from "./SettingsControls";
import { AgentIcon } from "./CustomAgentIcon";
import type { BridgeCapabilities, useAgentPlugins } from "./useAgentPlugins";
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

export function AgentPluginsSection({
  plugins,
  busy,
}: {
  plugins: ReturnType<typeof useAgentPlugins>;
  busy: boolean;
}) {
  const t = useT();
  const {
    bridgeStatus,
    bridgeBusy,
    bridgeError,
    extensionIdInput,
    setExtensionIdInput,
    pendingLocalAgent,
    setPendingLocalAgent,
    loadBridges,
    toggleAgentPlugin,
    allowExtensionId,
    removeExtensionId,
    pickLocalAgentDir,
    pickPendingLocalAgentIcon,
    addLocalAgent,
    removeLocalAgent,
    extensionIdValid,
    bridgeById,
    externalBridges,
  } = plugins;
  if (!bridgeStatus) return null;
  return (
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
            hint={t("Agent ID is generated automatically when you enable it.")}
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
              disabled={busy || bridgeBusy || !pendingLocalAgent.name.trim()}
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
                  <code className="configuration-text">{bridge.agentId}</code>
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
                  <code className="configuration-text">{agent.agentId}</code>
                }
                detail={
                  <>
                    <code className="configuration-text">
                      {agent.directory || `~/.agent-hud/agents/${agent.folder}`}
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
  );
}
