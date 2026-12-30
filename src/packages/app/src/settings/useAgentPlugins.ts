import { useCallback, useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { SettingsPaneProps } from "./SettingsPrimitives";
import type { Agent, Change } from "./CustomAgents";
export type BridgeCapabilities = {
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

export function useAgentPlugins(
  action: SettingsPaneProps["action"],
  setAgents: (rows: Agent[]) => void,
  load: () => Promise<void>,
) {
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
  return {
    discoveredIds,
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
  };
}

export function executableDefaultName(filePath: string): string {
  const base =
    filePath
      .replace(/[\\/]+$/, "")
      .split(/[\\/]/)
      .pop() ?? "";
  return base.replace(/\.(?:exe|cmd|bat|sh|mjs|cjs|js|py)$/i, "").trim();
}
