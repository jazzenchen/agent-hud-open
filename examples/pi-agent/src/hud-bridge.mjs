import { randomUUID } from "node:crypto";
import { EventEmitter } from "node:events";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import net from "node:net";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const DEFAULT_AGENT_ID = "custom-pi-example";
export const DEFAULT_AGENT_NAME = "Pi Example Agent";
export const BRIDGE_PROTOCOL_VERSION = 1;

export const DEFAULT_CAPABILITIES = Object.freeze({
  send: true,
  start: true,
  interrupt: true,
  focus: false,
  quota: false,
  hud_call: true,
  files: true,
  downloads: false,
});

const MODULE_DIR = dirname(fileURLToPath(import.meta.url));
export const DEFAULT_ICON_PATH = join(MODULE_DIR, "..", "assets", "pi-icon-48.png");

/**
 * Load a PNG icon file as a `data:image/png;base64,...` data URL.
 */
export function loadIconDataUrl(iconPath = DEFAULT_ICON_PATH) {
  try {
    if (!iconPath || !existsSync(iconPath)) return undefined;
    const raw = readFileSync(iconPath);
    if (!raw.length) return undefined;
    return `data:image/png;base64,${raw.toString("base64")}`;
  } catch {
    return undefined;
  }
}

/**
 * Resolve Agent HUD's data directory following NativePlatform::data_dir().
 *
 * Priority:
 *   1. Explicit override argument
 *   2. AGENTHUD_DATA_DIR or AGENT_HUD_DATA_DIR env var
 *   3. macOS: prefer whichever of `app.agenthud.mac` or `app.agenthud.next` has an active
 *      `custom-bridge.sock`, else whichever directory exists, defaulting to `app.agenthud.mac`.
 *   4. Linux: ${XDG_DATA_HOME:-~/.local/share}/app.agenthud.linux
 *   5. Windows: ${APPDATA:-~/AppData/Roaming}/app.agenthud.win
 */
export function resolveDataDir(overrideDir) {
  if (overrideDir) return overrideDir;

  const envDir = process.env.AGENTHUD_DATA_DIR || process.env.AGENT_HUD_DATA_DIR;
  if (envDir && envDir.trim()) return envDir.trim();

  const home = homedir();
  if (process.platform === "darwin") {
    const appSupport = join(home, "Library", "Application Support");
    const candidates = [
      join(appSupport, "app.agenthud.mac"),
      join(appSupport, "app.agenthud.next"),
    ];
    for (const dir of candidates) {
      if (existsSync(join(dir, "custom-bridge.sock"))) {
        return dir;
      }
    }
    for (const dir of candidates) {
      if (existsSync(dir)) {
        return dir;
      }
    }
    return candidates[0];
  }

  if (process.platform === "win32") {
    const appData = process.env.APPDATA || join(home, "AppData", "Roaming");
    return join(appData, "app.agenthud.win");
  }

  const xdg = process.env.XDG_DATA_HOME || join(home, ".local", "share");
  return join(xdg, "app.agenthud.linux");
}

export function resolveBridgeSocketPath(dataDir = resolveDataDir()) {
  return join(dataDir, "custom-bridge.sock");
}

export function resolveCustomAgentsPath(dataDir = resolveDataDir()) {
  return join(dataDir, "custom-agents.json");
}

export function resolveHookBinary(overrideBin) {
  if (overrideBin) return overrideBin;
  if (process.env.AGENTHUD_CLI) return process.env.AGENTHUD_CLI;
  return join(homedir(), ".agent-hud", "bin", "agent-hud");
}

/**
 * Validate custom agent IDs according to standard-hooks.md:
 * `custom-` followed by 1..56 lowercase ASCII letters, digits, or single hyphens.
 */
export function isValidCustomAgentId(agentId) {
  return /^custom-[a-z0-9](?:[a-z0-9-]{0,54}[a-z0-9])?$/.test(agentId) && !agentId.includes("--");
}

/**
 * Register a custom agent in `<data_dir>/custom-agents.json`.
 * Writes `{ name, icon }` when an icon data URL is available (falling back to `displayName`).
 */
export function registerCustomAgent(
  agentId = DEFAULT_AGENT_ID,
  displayName = DEFAULT_AGENT_NAME,
  dataDir = resolveDataDir(),
  icon = loadIconDataUrl(),
) {
  if (!isValidCustomAgentId(agentId)) {
    throw new Error(
      `Invalid custom agent ID "${agentId}". Expected "custom-<slug>" with lowercase ASCII letters, digits, and single hyphens.`,
    );
  }

  const registryPath = resolveCustomAgentsPath(dataDir);
  mkdirSync(dirname(registryPath), { recursive: true, mode: 0o700 });

  let registry = {};
  if (existsSync(registryPath)) {
    const raw = readFileSync(registryPath, "utf8").trim();
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
        registry = parsed;
      }
    }
  }

  const entry = icon ? { name: displayName, icon } : { name: displayName };
  const prev = registry[agentId];
  const alreadyRegistered =
    prev &&
    typeof prev === "object" &&
    prev.name === entry.name &&
    prev.icon === entry.icon;
  registry[agentId] = entry;

  const tmpPath = `${registryPath}.${process.pid}.tmp`;
  writeFileSync(tmpPath, JSON.stringify(registry, null, 2) + "\n", { mode: 0o600 });
  renameSync(tmpPath, registryPath);

  return { registryPath, agentId, displayName, icon, alreadyRegistered };
}

/**
 * Bidirectional bridge client for Agent HUD's port-free Unix socket (`custom-bridge.sock`)
 * with automatic fallback to `~/.agent-hud/bin/agent-hud hook <agent_id>`.
 */
export class HudBridge extends EventEmitter {
  constructor(options = {}) {
    super();
    this.agentId = options.agentId || DEFAULT_AGENT_ID;
    this.name = options.name || DEFAULT_AGENT_NAME;
    this.icon = options.icon !== undefined ? options.icon : loadIconDataUrl();
    this.capabilities = { ...DEFAULT_CAPABILITIES, ...(options.capabilities || {}) };
    this.dataDir = resolveDataDir(options.dataDir);
    this.socketPath = options.socketPath || resolveBridgeSocketPath(this.dataDir);
    this.hookBinary = resolveHookBinary(options.hookBinary);
    this.reconnect = options.reconnect !== false;
    this.reconnectDelayMs = options.reconnectDelayMs ?? 2000;
    this.maxReconnectDelayMs = options.maxReconnectDelayMs ?? 15000;
    this.commandHandler = options.onCommand || null;
    this.logger = options.logger || (() => {});

    this.socket = null;
    this.connected = false;
    this.closed = false;
    this.buffer = "";
    this.reconnectTimer = null;
    this.currentBackoffMs = this.reconnectDelayMs;
    this.connectPromise = null;
    this.pendingHudCalls = new Map();
  }

  setCommandHandler(handler) {
    this.commandHandler = handler;
  }

  /**
   * Attempt to connect to `<data_dir>/custom-bridge.sock` and send the `hello` handshake.
   * Resolves to `true` if connected, `false` if unavailable (bridge stays in fallback mode
   * and will retry in the background when `reconnect` is enabled).
   */
  connect() {
    if (this.closed) return Promise.resolve(false);
    if (this.connected) return Promise.resolve(true);
    if (this.connectPromise) return this.connectPromise;

    this.connectPromise = new Promise((resolve) => {
      let settled = false;
      const finish = (ok) => {
        if (!settled) {
          settled = true;
          this.connectPromise = null;
          resolve(ok);
        }
      };

      const socket = net.createConnection(this.socketPath);
      this.socket = socket;
      this.buffer = "";

      socket.on("connect", () => {
        this.connected = true;
        this.currentBackoffMs = this.reconnectDelayMs;
        this.sendFrame({
          type: "hello",
          agent_id: this.agentId,
          name: this.name,
          ...(this.icon ? { icon: this.icon } : {}),
          version: BRIDGE_PROTOCOL_VERSION,
          capabilities: this.capabilities,
        });
        this.logger(`[hud-bridge] connected to ${this.socketPath} as ${this.agentId}`);
        this.emit("connected", { socketPath: this.socketPath, agentId: this.agentId });
        finish(true);
      });

      socket.on("data", (chunk) => {
        this.buffer += chunk.toString("utf8");
        let newlineIdx;
        while ((newlineIdx = this.buffer.indexOf("\n")) !== -1) {
          const line = this.buffer.slice(0, newlineIdx).trim();
          this.buffer = this.buffer.slice(newlineIdx + 1);
          if (line) this.#handleLine(line);
        }
      });

      socket.on("error", (err) => {
        this.logger(`[hud-bridge] socket unavailable (${err.code || err.message}); hook fallback active`);
        this.emit("socket_error", err);
        finish(false);
      });

      socket.on("close", () => {
        const wasConnected = this.connected;
        this.connected = false;
        if (this.socket === socket) {
          this.socket = null;
        }
        this.#rejectPendingHudCalls(new Error("Disconnected from custom-bridge.sock"));
        if (wasConnected) {
          this.logger("[hud-bridge] disconnected from custom-bridge.sock");
          this.emit("disconnected");
        }
        finish(false);
        this.#scheduleReconnect();
      });
    });

    return this.connectPromise;
  }

  /**
   * Send a raw NDJSON frame over the bridge socket.
   */
  sendFrame(frame) {
    if (!this.connected || !this.socket || this.socket.destroyed) {
      return false;
    }
    this.socket.write(JSON.stringify(frame) + "\n", "utf8");
    return true;
  }

  /**
   * Emit a standard Agent HUD upstream event (e.g. `session.created`, `session.turn.started`,
   * `session.turn.completed`, `session.turn.failed`, `session.turn.interrupted`,
   * `session.waiting`, `session.ended`, `session.request.opened`).
   *
   * Uses the live `custom-bridge.sock` when connected, falling back to invoking
   * `~/.agent-hud/bin/agent-hud hook <agent_id>` otherwise.
   */
  async emitEvent(event) {
    if (this.connected && this.sendFrame({ type: "event", event })) {
      return { transport: "bridge", ok: true };
    }
    return this.#emitViaHookCli(event, { waitForDecision: false });
  }

  /**
   * Emit a `session.request.opened` approval request.
   *
   * Per standard-hooks.md: never treat silence or exit status as approval.
   * When delivered via the CLI hook, reads the JSON decision from stdout if available.
   * When delivered over the bridge socket, emits the event and returns `{ transport: "bridge", decision: null }`
   * unless an explicit decision response is wired.
   */
  async requestApproval(event, { timeoutMs = 30000 } = {}) {
    if (this.connected && this.sendFrame({ type: "event", event })) {
      return { transport: "bridge", ok: true, decision: null };
    }
    return this.#emitViaHookCli(event, { waitForDecision: true, timeoutMs });
  }

  /**
   * Reverse control: invoke an Agent HUD tool (`list_sessions`, `send_message`, `start_session`, etc.)
   * over `custom-bridge.sock` via `hud_call` and resolve on the matching `hud_result`.
   */
  hudCall(method, args = {}, timeoutMs = 15000) {
    if (!this.connected) {
      return Promise.reject(new Error("Cannot execute hud_call: not connected to custom-bridge.sock"));
    }

    const id = `hud-${randomUUID().slice(0, 8)}`;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pendingHudCalls.delete(id);
        reject(new Error(`hud_call "${method}" timed out after ${timeoutMs}ms`));
      }, timeoutMs);
      timer.unref();

      this.pendingHudCalls.set(id, {
        resolve: (result) => {
          clearTimeout(timer);
          resolve(result);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });

      const sent = this.sendFrame({
        type: "hud_call",
        id,
        method,
        arguments: args,
      });
      if (!sent) {
        clearTimeout(timer);
        this.pendingHudCalls.delete(id);
        reject(new Error("Failed to write hud_call frame to socket"));
      }
    });
  }

  close() {
    this.closed = true;
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    this.#rejectPendingHudCalls(new Error("Bridge closed"));
    if (this.socket && !this.socket.destroyed) {
      this.socket.end();
      this.socket.destroy();
    }
    this.socket = null;
    this.connected = false;
  }

  #rejectPendingHudCalls(err) {
    for (const [, pending] of this.pendingHudCalls) {
      pending.reject(err);
    }
    this.pendingHudCalls.clear();
  }

  #scheduleReconnect() {
    if (this.closed || !this.reconnect || this.reconnectTimer) return;
    const delay = this.currentBackoffMs;
    this.currentBackoffMs = Math.min(this.currentBackoffMs * 2, this.maxReconnectDelayMs);
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      this.connect().catch(() => {});
    }, delay);
    this.reconnectTimer.unref();
  }

  #handleLine(line) {
    let msg;
    try {
      msg = JSON.parse(line);
    } catch (err) {
      this.logger(`[hud-bridge] ignoring malformed NDJSON frame: ${err.message}`);
      return;
    }

    if (msg.type === "command") {
      this.#dispatchCommand(msg).catch((err) => {
        this.logger(`[hud-bridge] command dispatch error: ${err.message}`);
      });
      return;
    }

    if (msg.type === "hud_result" && msg.id && this.pendingHudCalls.has(msg.id)) {
      const pending = this.pendingHudCalls.get(msg.id);
      this.pendingHudCalls.delete(msg.id);
      if (msg.ok) {
        pending.resolve(msg.result);
      } else {
        pending.reject(new Error(msg.error || `hud_call "${msg.id}" failed`));
      }
      return;
    }

    this.emit("frame", msg);
  }

  async #dispatchCommand(cmd) {
    const id = cmd.id || "";
    let result = {
      type: "command_result",
      id,
      ok: false,
      session_id: cmd.session_id || undefined,
      error: "No command handler registered",
    };

    if (this.commandHandler) {
      try {
        const res = await this.commandHandler(cmd);
        result = {
          type: "command_result",
          id,
          ok: Boolean(res?.ok ?? true),
          session_id: res?.session_id ?? cmd.session_id ?? undefined,
          ...(res?.reply !== undefined ? { reply: String(res.reply) } : {}),
          ...(res?.error ? { error: String(res.error) } : {}),
        };
      } catch (err) {
        result = {
          type: "command_result",
          id,
          ok: false,
          session_id: cmd.session_id || undefined,
          error: err instanceof Error ? err.message : String(err),
        };
      }
    }

    this.sendFrame(result);
    this.emit("command_result", result);
  }

  #emitViaHookCli(event, { waitForDecision = false, timeoutMs = 5000 } = {}) {
    if (!existsSync(this.hookBinary)) {
      return Promise.resolve({
        transport: "none",
        ok: false,
        decision: null,
        error: `Hook CLI not found at ${this.hookBinary}`,
      });
    }

    return new Promise((resolve) => {
      const child = spawn(this.hookBinary, ["hook", this.agentId], {
        stdio: ["pipe", "pipe", "pipe"],
      });

      let stdout = "";
      let stderr = "";
      let finished = false;

      const timer = setTimeout(() => {
        if (!finished) {
          finished = true;
          child.kill("SIGTERM");
          resolve({ transport: "cli", ok: false, decision: null, error: "Hook CLI timed out" });
        }
      }, timeoutMs);
      timer.unref();

      child.stdout.on("data", (d) => {
        stdout += d.toString("utf8");
      });
      child.stderr.on("data", (d) => {
        stderr += d.toString("utf8");
      });

      child.on("error", (err) => {
        if (finished) return;
        finished = true;
        clearTimeout(timer);
        resolve({ transport: "cli", ok: false, decision: null, error: err.message });
      });

      child.on("close", (code) => {
        if (finished) return;
        finished = true;
        clearTimeout(timer);

        let decision = null;
        if (waitForDecision && stdout.trim()) {
          try {
            const parsed = JSON.parse(stdout.trim());
            if (parsed && parsed.request_id === event.request_id && typeof parsed.decision === "string") {
              decision = parsed;
            }
          } catch {
            decision = null;
          }
        }

        resolve({
          transport: "cli",
          ok: code === 0,
          decision,
          ...(stderr.trim() ? { error: stderr.trim() } : {}),
        });
      });

      child.stdin.end(JSON.stringify(event) + "\n", "utf8");
    });
  }
}
