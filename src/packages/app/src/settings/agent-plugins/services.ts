// The host calls behind what Agent HUD puts into agents: which clients have Agent HUD's MCP
// server, and the state of Agent HUD's Claude Code and DeepSeek Harness
// plugins. Pictures and tests pass fakes with the same shapes.
import { invoke, isTauri } from "@tauri-apps/api/core";

/** native_mcp_clients: which clients have Agent HUD's MCP server, and the
 * command and settings to add it by hand. */
export interface MCPClientsStatus {
  ready: boolean;
  notice: string | null;
  json: unknown;
  clients: {
    id: string;
    name: string;
    available: boolean;
    installed: boolean;
    /** The client's own command that adds the server; null when Agent HUD edits its settings file. */
    command: string | null;
  }[];
}
export type MCPClientsService = (
  action: "status" | "install" | "remove",
  client?: string,
) => Promise<MCPClientsStatus>;

export const nativeClients: MCPClientsService = async (action, client) => {
  if (!isTauri())
    return { ready: false, notice: null, json: null, clients: [] };
  return invoke<MCPClientsStatus>("native_mcp_clients", {
    action,
    client: client ?? null,
  });
};

/** native_claude_plugin: whether Claude Code is here, whether it lists Agent
 * HUD's plugin, and how many sessions run it now. */
export interface ClaudePluginStatus {
  found: boolean;
  installed: boolean;
  sessions: number;
  /** Claude's plugin only: the version Claude has installed (null: none),
   * the one this release brings, whether Claude's settings have it on
   * (false: the person turned it off; null: not named, so off), and the
   * one thing that would set it right (null: nothing). */
  version?: string | null;
  shipped?: string;
  enabled?: boolean | null;
  fix?: "install" | "update" | "enable" | null;
}
export type ClaudePluginService = (
  action: "status" | "install" | "remove" | "update" | "enable",
) => Promise<ClaudePluginStatus>;

export const nativePlugin: ClaudePluginService = async (action) => {
  if (!isTauri()) return { found: false, installed: false, sessions: 0 };
  return invoke<ClaudePluginStatus>("native_claude_plugin", { action });
};

/** native_deepseek_plugin: whether DeepSeek Harness is here, whether its home
 * patch loads Agent HUD's plugin, and how many sessions run it now. */
export const nativeDeepSeekPlugin: ClaudePluginService = async (action) => {
  if (!isTauri()) return { found: false, installed: false, sessions: 0 };
  return invoke<ClaudePluginStatus>("native_deepseek_plugin", { action });
};

/** The clients the host can give HUD tools to (hud_tools::CLIENTS), in page
 * order. `plugin`: the client has an Agent HUD plugin of its own; `live`:
 * it loads the plugin into open sessions by itself. */
export const knownClients: {
  id: string;
  name: string;
  logo: string;
  plugin?: { live: boolean };
}[] = [
  {
    id: "claudeCode",
    name: "Claude Code",
    logo: "claude",
    plugin: { live: false },
  },
  { id: "codex", name: "Codex", logo: "codex" },
  { id: "cursor", name: "Cursor", logo: "cursor" },
  {
    id: "deepseek",
    name: "DeepSeek Harness",
    logo: "deepseek",
    plugin: { live: true },
  },
  { id: "antigravity", name: "Antigravity", logo: "antigravity" },
  { id: "zcode", name: "ZCode", logo: "zcode" },
  { id: "workbuddy", name: "WorkBuddy", logo: "workbuddy" },
  { id: "kimi", name: "Kimi Code", logo: "kimi" },
  { id: "qoder", name: "Qoder", logo: "qoder" },
  { id: "trae", name: "TRAE", logo: "trae" },
  { id: "traeCn", name: "TRAE CN", logo: "trae" },
  { id: "pi", name: "Pi", logo: "pi" },
  { id: "opencode", name: "OpenCode", logo: "opencode" },
];

/** The last statuses read, so the page opens without a blank. */
export const cache: {
  clients: MCPClientsStatus | null;
  plugins: Record<string, ClaudePluginStatus | null>;
} = { clients: null, plugins: {} };
