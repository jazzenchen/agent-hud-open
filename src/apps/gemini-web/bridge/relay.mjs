// A small MCP client of Agent HUD's relay (`<app> --mcp`): newline-delimited JSON-RPC over the relay's stdio. The relay
// starts with this process named as its parent (AGENTHUD_MCP_PARENT) and without Claude Code's session variable, so Agent
// HUD names the caller from the bridge's note in `calls/<pid>/` (`host::tools::caller`), never a Claude Code session.
import { spawn as spawnProcess } from "node:child_process";
import { createInterface } from "node:readline";

const PROTOCOL = "2025-06-18";
const START_MS = 20_000;

/** The relay's environment: this process as the caller's, and no inherited Claude Code session. */
export function relayEnvironment(env, parent) {
  const out = { ...env, AGENTHUD_MCP_PARENT: String(parent) };
  delete out.CLAUDE_CODE_SESSION_ID;
  delete out.AGENTHUD_MCP_CLIENT;
  return out;
}

/** A tool's answer: its structured content, else its text read as JSON, else the text. */
export function unwrap(result) {
  const text = (result?.content ?? [])
    .filter((part) => part?.type === "text" && typeof part.text === "string")
    .map((part) => part.text)
    .join("\n");
  let value = result?.structuredContent;
  if (value === undefined && text) {
    try {
      value = JSON.parse(text);
    } catch {
      value = text;
    }
  }
  return { error: Boolean(result?.isError), value: value ?? null, text };
}

export class Relay {
  #child = null;
  #started = null;
  #next = 0;
  #pending = new Map();
  #stderr = "";

  constructor(
    command,
    {
      args = ["--mcp"],
      env = process.env,
      parent = process.pid,
      timeoutMs = 150_000,
      spawn,
    } = {},
  ) {
    this.command = command;
    this.args = args;
    this.env = env;
    this.parent = parent;
    this.timeoutMs = timeoutMs;
    this.spawn = spawn ?? spawnProcess;
  }

  /** Calls Agent HUD's tool `name`; resolves with its unwrapped answer. */
  async call(name, args) {
    await this.#ready();
    return unwrap(
      await this.#request(
        "tools/call",
        { name, arguments: args ?? {} },
        this.timeoutMs,
      ),
    );
  }

  /** The names of the tools the relay lists now: the agent message tools only while that switch is on. */
  async tools() {
    await this.#ready();
    const listed = await this.#request("tools/list", {}, START_MS);
    return (listed?.tools ?? []).map((tool) => tool.name);
  }

  close() {
    this.#child?.kill();
    this.#child = null;
    this.#started = null;
  }

  #ready() {
    this.#started ??= this.#start().catch((error) => {
      this.close();
      throw error;
    });
    return this.#started;
  }

  async #start() {
    const child = this.spawn(this.command, this.args, {
      env: relayEnvironment(this.env, this.parent),
      stdio: ["pipe", "pipe", "pipe"],
    });
    this.#child = child;
    const gone = (why) => {
      if (this.#child === child) {
        this.#child = null;
        this.#started = null;
      }
      const detail = this.#stderr.trim().split("\n").at(-1);
      for (const [, waiting] of this.#pending)
        waiting.reject(new Error(why + (detail ? ": " + detail : "")));
      this.#pending.clear();
    };
    child.on("error", (error) =>
      gone("Agent HUD's relay could not start (" + error.message + ")"),
    );
    child.on("exit", () => gone("Agent HUD's relay exited"));
    child.stderr?.on("data", (chunk) => {
      this.#stderr = (this.#stderr + chunk.toString("utf8")).slice(-2048);
    });
    createInterface({ input: child.stdout }).on("line", (line) =>
      this.#receive(line),
    );
    await this.#request(
      "initialize",
      {
        protocolVersion: PROTOCOL,
        capabilities: {},
        clientInfo: { name: "agent-hud-gemini-web", version: "0.1.0" },
      },
      START_MS,
    );
    this.#send({ jsonrpc: "2.0", method: "notifications/initialized" });
  }

  #request(method, params, timeout) {
    const id = ++this.#next;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#pending.delete(id);
        const error = new Error(
          "No answer from Agent HUD's relay to " + method,
        );
        error.code = "ETIMEDOUT";
        reject(error);
      }, timeout);
      const settle = (done) => (value) => {
        clearTimeout(timer);
        done(value);
      };
      this.#pending.set(id, {
        resolve: settle(resolve),
        reject: settle(reject),
      });
      this.#send({ jsonrpc: "2.0", id, method, params });
    });
  }

  #send(message) {
    try {
      this.#child?.stdin.write(JSON.stringify(message) + "\n");
    } catch {
      /* The exit handler rejects what waits. */
    }
  }

  #receive(line) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return;
    }
    if (message?.method && message.id !== undefined) {
      // The relay's own requests: it may ping; this client offers nothing else.
      this.#send(
        message.method === "ping"
          ? { jsonrpc: "2.0", id: message.id, result: {} }
          : {
              jsonrpc: "2.0",
              id: message.id,
              error: { code: -32601, message: "Method not found" },
            },
      );
      return;
    }
    const waiting = this.#pending.get(message?.id);
    if (!waiting) return;
    this.#pending.delete(message.id);
    if (message.error)
      waiting.reject(
        new Error(
          message.error.message || "Agent HUD's relay refused the call",
        ),
      );
    else waiting.resolve(message.result ?? {});
  }
}
