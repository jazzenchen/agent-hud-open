import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { EventEmitter } from "node:events";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

function extractAssistantText(message) {
  if (!message) return "";
  const content = message.content;
  if (typeof content === "string") return content;
  if (Array.isArray(content)) {
    return content
      .filter((part) => part?.type === "text" && typeof part.text === "string")
      .map((part) => part.text)
      .join("");
  }
  return "";
}

function extractUsage(message, fallbackModel) {
  const u = message?.usage;
  if (!u && !fallbackModel) return undefined;
  const usage = {};
  const model = message?.model || fallbackModel;
  if (model) usage.model = model;
  if (typeof u?.input === "number") usage.input_tokens = u.input;
  else if (typeof u?.input_tokens === "number") usage.input_tokens = u.input_tokens;
  if (typeof u?.output === "number") usage.output_tokens = u.output;
  else if (typeof u?.output_tokens === "number") usage.output_tokens = u.output_tokens;
  return Object.keys(usage).length > 0 ? usage : undefined;
}

/**
 * Save incoming bridge `attachments` (`[{ name, mime, base64 }]`) into a temp directory
 * under `os.tmpdir()/agent-hud-pi-attachments/<batch-id>/` and return their saved paths.
 */
export function materializeAttachments(attachments) {
  if (!Array.isArray(attachments) || attachments.length === 0) return [];
  const batchDir = join(tmpdir(), "agent-hud-pi-attachments", randomUUID().slice(0, 8));
  mkdirSync(batchDir, { recursive: true, mode: 0o700 });

  const saved = [];
  attachments.forEach((att, idx) => {
    if (!att || typeof att.base64 !== "string") return;
    const rawName = typeof att.name === "string" && att.name.trim() ? basename(att.name.trim()) : `attachment-${idx + 1}`;
    const safeName = rawName.replace(/[^a-zA-Z0-9._-]/g, "_") || `attachment-${idx + 1}`;
    const filePath = join(batchDir, safeName);
    writeFileSync(filePath, Buffer.from(att.base64, "base64"), { mode: 0o600 });
    saved.push({
      name: rawName,
      mime: att.mime || "application/octet-stream",
      path: filePath,
    });
  });
  return saved;
}

function appendAttachmentPaths(promptText, savedAttachments) {
  if (!savedAttachments || savedAttachments.length === 0) return promptText;
  const lines = savedAttachments.map((a) => `- ${a.name} (${a.mime}): ${a.path}`);
  return `${promptText}\n\n[Attached files]\n${lines.join("\n")}`;
}

/**
 * Wraps the real Pi CLI in headless RPC mode (`pi --mode rpc`) and bridges
 * Pi's turn, tool, compaction, and extension UI events into Agent HUD's
 * standard event schema via `HudBridge`.
 */
export class PiRunner extends EventEmitter {
  constructor(options = {}) {
    super();
    this.hudBridge = options.hudBridge;
    this.cwd = options.cwd || process.cwd();
    this.piBin = options.piBin || process.env.PI_BIN || "pi";
    this.piArgs = options.piArgs || [];
    this.title = options.title || "Pi Example Session";
    this.logger = options.logger || (() => {});

    this.child = null;
    this.stdoutBuffer = "";
    this.pendingRpc = new Map();
    this.turnWaiters = [];
    this.sessionId = null;
    this.modelId = null;
    this.activeTurn = null;
    this.lastStopReason = null;
    this.lastAssistantText = "";
    this.lastUsage = undefined;
    this.lastError = null;
    this.started = false;
    this.closed = false;
  }

  getSessionId() {
    return this.sessionId;
  }

  isBusy() {
    return Boolean(this.activeTurn);
  }

  async start() {
    if (this.started) return this.sessionId;
    this.started = true;

    const args = ["--mode", "rpc", ...this.piArgs];
    this.child = spawn(this.piBin, args, {
      cwd: this.cwd,
      stdio: ["pipe", "pipe", "pipe"],
      env: process.env,
    });

    this.child.stdout.on("data", (chunk) => {
      this.stdoutBuffer += chunk.toString("utf8");
      let idx;
      while ((idx = this.stdoutBuffer.indexOf("\n")) !== -1) {
        const line = this.stdoutBuffer.slice(0, idx).trim();
        this.stdoutBuffer = this.stdoutBuffer.slice(idx + 1);
        if (line) this.#handlePiLine(line);
      }
    });

    this.child.stderr.on("data", (chunk) => {
      const text = chunk.toString("utf8").trim();
      if (text) this.logger(`[pi stderr] ${text}`);
    });

    this.child.on("error", (err) => {
      this.emit("error", err);
    });

    this.child.on("exit", (code, signal) => {
      const exitErr = new Error(`pi process exited (${code ?? signal})`);
      for (const [, pending] of this.pendingRpc) {
        pending.reject(exitErr);
      }
      this.pendingRpc.clear();
      this.#resolveTurnWaiters({ status: "failed", error: exitErr.message });

      if (!this.closed && this.sessionId) {
        this.hudBridge
          ?.emitEvent({
            type: "session.ended",
            session_id: this.sessionId,
            reason: signal ? `signal:${signal}` : `exit:${code ?? 0}`,
          })
          .catch(() => {});
      }
      this.emit("exit", { code, signal });
    });

    const state = await this.#rpc({ type: "get_state" });
    this.sessionId = state?.sessionId || `pi-${randomUUID().slice(0, 8)}`;
    this.modelId = state?.model?.id || null;
    if (state?.sessionName) this.title = state.sessionName;

    await this.hudBridge?.emitEvent({
      type: "session.created",
      session_id: this.sessionId,
      cwd: this.cwd,
      title: this.title,
    });

    return this.sessionId;
  }

  async sendMessage(text, { sessionId, requireReply = false, attachments, timeoutMs = 120000 } = {}) {
    if (!this.started) await this.start();
    if (sessionId && this.sessionId && sessionId !== this.sessionId) {
      this.logger(`[pi-runner] note: command targeted ${sessionId}, routing to active session ${this.sessionId}`);
    }

    const basePrompt = String(text ?? "").trim();
    if (!basePrompt) {
      throw new Error("Prompt text must not be empty");
    }

    const saved = materializeAttachments(attachments);
    const promptText = appendAttachmentPaths(basePrompt, saved);

    // Track the prompt so agent_start can attach it to session.turn.started.
    this.pendingPrompt = promptText;
    const turnFinished = requireReply ? this.#waitForNextTurnEnd(timeoutMs) : null;

    const cmd = this.activeTurn
      ? { type: "prompt", message: promptText, streamingBehavior: "steer" }
      : { type: "prompt", message: promptText };

    await this.#rpc(cmd);

    if (requireReply && turnFinished) {
      const outcome = await turnFinished;
      if (outcome.status === "completed") {
        return { ok: true, session_id: this.sessionId, reply: outcome.message || "" };
      }
      return {
        ok: false,
        session_id: this.sessionId,
        error: outcome.error || `Pi turn ended with status "${outcome.status}"`,
      };
    }

    return { ok: true, session_id: this.sessionId };
  }

  async startSession({ title, text, requireReply = false, attachments, timeoutMs = 120000 } = {}) {
    if (!this.started) await this.start();

    const prevSessionId = this.sessionId;
    const res = await this.#rpc({ type: "new_session" });
    if (res?.cancelled) {
      return { ok: false, session_id: this.sessionId, error: "Session creation cancelled" };
    }

    if (prevSessionId) {
      await this.hudBridge?.emitEvent({
        type: "session.ended",
        session_id: prevSessionId,
        reason: "switched",
      });
    }

    if (title) {
      this.title = title;
      await this.#rpc({ type: "set_session_name", name: title }).catch(() => {});
    }

    const state = await this.#rpc({ type: "get_state" });
    this.sessionId = state?.sessionId || `pi-${randomUUID().slice(0, 8)}`;
    this.modelId = state?.model?.id || this.modelId;

    await this.hudBridge?.emitEvent({
      type: "session.created",
      session_id: this.sessionId,
      cwd: this.cwd,
      title: title || state?.sessionName || this.title,
    });

    if (text && String(text).trim()) {
      return this.sendMessage(text, {
        sessionId: this.sessionId,
        requireReply,
        attachments,
        timeoutMs,
      });
    }

    return { ok: true, session_id: this.sessionId };
  }

  async interrupt() {
    if (!this.started) return { ok: true, session_id: this.sessionId };
    if (this.activeTurn) {
      this.activeTurn.aborted = true;
    }
    await this.#rpc({ type: "abort" });
    return { ok: true, session_id: this.sessionId };
  }

  async triggerSampleApproval() {
    if (!this.sessionId) await this.start();
    const requestId = `req-${randomUUID().slice(0, 8)}`;
    const res = await this.hudBridge?.requestApproval({
      type: "session.request.opened",
      session_id: this.sessionId,
      turn_id: this.activeTurn?.id,
      request_id: requestId,
      kind: "permission",
      tool: "bash",
      request: {
        title: "Allow Pi example agent to run a shell check?",
        input: "git status --short",
      },
    });
    return { requestId, ...res };
  }

  async shutdown(reason = "shutdown") {
    this.closed = true;
    if (this.sessionId) {
      await this.hudBridge?.emitEvent({
        type: "session.ended",
        session_id: this.sessionId,
        reason,
      });
    }
    if (this.child && !this.child.killed) {
      this.child.kill("SIGTERM");
    }
  }

  #waitForNextTurnEnd(timeoutMs) {
    return new Promise((resolve) => {
      const waiter = { resolve: null, timer: null };
      waiter.timer = setTimeout(() => {
        this.turnWaiters = this.turnWaiters.filter((w) => w !== waiter);
        resolve({ status: "timeout", error: `Timed out waiting for Pi reply after ${timeoutMs}ms` });
      }, timeoutMs);
      waiter.timer.unref();
      waiter.resolve = (outcome) => {
        clearTimeout(waiter.timer);
        resolve(outcome);
      };
      this.turnWaiters.push(waiter);
    });
  }

  #resolveTurnWaiters(outcome) {
    if (this.turnWaiters.length === 0) return;
    const waiters = this.turnWaiters.splice(0, this.turnWaiters.length);
    for (const waiter of waiters) {
      waiter.resolve(outcome);
    }
  }

  #rpc(command, timeoutMs = 15000) {
    if (!this.child || this.child.killed || !this.child.stdin.writable) {
      return Promise.reject(new Error("pi RPC process is not running"));
    }

    const id = `rpc-${randomUUID().slice(0, 8)}`;
    const payload = { ...command, id };

    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pendingRpc.delete(id);
        reject(new Error(`pi RPC command "${command.type}" timed out`));
      }, timeoutMs);
      timer.unref();

      this.pendingRpc.set(id, {
        resolve: (data) => {
          clearTimeout(timer);
          resolve(data);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });

      this.child.stdin.write(JSON.stringify(payload) + "\n", "utf8");
    });
  }

  #handlePiLine(line) {
    let msg;
    try {
      msg = JSON.parse(line);
    } catch {
      return;
    }

    if (msg.type === "response" && msg.id && this.pendingRpc.has(msg.id)) {
      const pending = this.pendingRpc.get(msg.id);
      this.pendingRpc.delete(msg.id);
      if (msg.success) {
        pending.resolve(msg.data);
      } else {
        pending.reject(new Error(msg.error || `pi RPC "${msg.command}" failed`));
      }
      return;
    }

    this.#handlePiEvent(msg).catch((err) => {
      this.logger(`[pi-runner] event handling error: ${err.message}`);
    });
  }

  async #handlePiEvent(event) {
    switch (event.type) {
      case "agent_start": {
        if (!this.activeTurn) {
          this.activeTurn = {
            id: `turn-${randomUUID().slice(0, 8)}`,
            prompt: this.pendingPrompt || undefined,
            aborted: false,
          };
          this.pendingPrompt = undefined;
          this.lastStopReason = null;
          this.lastAssistantText = "";
          this.lastUsage = undefined;
          this.lastError = null;

          await this.hudBridge?.emitEvent({
            type: "session.turn.started",
            session_id: this.sessionId,
            turn_id: this.activeTurn.id,
            ...(this.activeTurn.prompt ? { prompt: this.activeTurn.prompt } : {}),
          });
          this.emit("turn_started", this.activeTurn);
        }
        break;
      }

      case "message_update": {
        const delta = event.assistantMessageEvent;
        if (delta?.type === "text_delta" && typeof delta.delta === "string") {
          this.emit("text_delta", delta.delta);
        }
        break;
      }

      case "message_end": {
        const message = event.message;
        if (message?.role === "assistant") {
          this.lastStopReason = message.stopReason || this.lastStopReason;
          if (message.errorMessage) this.lastError = message.errorMessage;
          const text = extractAssistantText(message);
          if (text.trim()) this.lastAssistantText = text.slice(0, 40000);
          this.lastUsage = extractUsage(message, this.modelId);
        }
        break;
      }

      case "tool_execution_start": {
        this.emit("tool_start", { toolName: event.toolName, args: event.args });
        break;
      }

      case "tool_execution_end": {
        this.emit("tool_end", { toolName: event.toolName, isError: Boolean(event.isError) });
        break;
      }

      case "compaction_end": {
        if (this.sessionId) {
          await this.hudBridge?.emitEvent({
            type: "session.context.compacted",
            session_id: this.sessionId,
            trigger: "auto",
          });
        }
        break;
      }

      case "extension_ui_request": {
        await this.#handleExtensionUiRequest(event);
        break;
      }

      case "agent_end": {
        // Newer Pi builds emit `agent_settled`; if `willContinue` is false we settle here.
        if (event.willContinue === false) {
          await this.#settleTurn();
        }
        break;
      }

      case "agent_settled": {
        await this.#settleTurn();
        break;
      }

      default:
        break;
    }
  }

  async #handleExtensionUiRequest(req) {
    if (!this.sessionId) return;
    if (req.method === "confirm") {
      const result = await this.hudBridge?.requestApproval({
        type: "session.request.opened",
        session_id: this.sessionId,
        turn_id: this.activeTurn?.id,
        request_id: req.id,
        kind: "permission",
        tool: "pi_extension",
        request: {
          title: req.title || "Pi extension confirmation",
          input: req.message || "",
        },
      });
      const decision = result?.decision?.decision;
      const response =
        decision === "allow"
          ? { type: "extension_ui_response", id: req.id, confirmed: true }
          : decision === "deny"
            ? { type: "extension_ui_response", id: req.id, confirmed: false }
            : { type: "extension_ui_response", id: req.id, cancelled: true };
      this.child?.stdin.write(JSON.stringify(response) + "\n", "utf8");
    } else if (req.method === "select" || req.method === "input" || req.method === "editor") {
      // Never auto-approve unknown interactive UI prompts in headless mode.
      this.child?.stdin.write(
        JSON.stringify({ type: "extension_ui_response", id: req.id, cancelled: true }) + "\n",
        "utf8",
      );
    }
  }

  async #settleTurn() {
    if (!this.activeTurn) return;
    const turn = this.activeTurn;
    this.activeTurn = null;

    let outcome;
    if (turn.aborted || this.lastStopReason === "aborted") {
      await this.hudBridge?.emitEvent({
        type: "session.turn.interrupted",
        session_id: this.sessionId,
        turn_id: turn.id,
      });
      outcome = { turnId: turn.id, status: "interrupted", error: "Turn interrupted" };
      this.emit("turn_ended", outcome);
    } else if (this.lastStopReason === "error" || this.lastError) {
      await this.hudBridge?.emitEvent({
        type: "session.turn.failed",
        session_id: this.sessionId,
        turn_id: turn.id,
        error: this.lastError || "Pi turn failed",
      });
      outcome = { turnId: turn.id, status: "failed", error: this.lastError || "Pi turn failed" };
      this.emit("turn_ended", outcome);
    } else {
      await this.hudBridge?.emitEvent({
        type: "session.turn.completed",
        session_id: this.sessionId,
        turn_id: turn.id,
        message: this.lastAssistantText || undefined,
        usage: this.lastUsage,
      });
      outcome = {
        turnId: turn.id,
        status: "completed",
        message: this.lastAssistantText,
      };
      this.emit("turn_ended", outcome);
    }

    this.#resolveTurnWaiters(outcome);

    await this.hudBridge?.emitEvent({
      type: "session.waiting",
      session_id: this.sessionId,
      message: "Waiting for next prompt",
    });
  }
}

/**
 * Offline mock Pi runner (`--mock`) for testing full bidirectional Agent HUD
 * integration without an LLM API key or local `pi` installation.
 */
export class MockPiRunner extends EventEmitter {
  constructor(options = {}) {
    super();
    this.hudBridge = options.hudBridge;
    this.cwd = options.cwd || process.cwd();
    this.title = options.title || "Pi Example Session (Mock)";
    this.stepDelayMs = options.stepDelayMs ?? 120;
    this.demoApproval = Boolean(options.demoApproval);
    this.sessionId = null;
    this.activeTurn = null;
    this.started = false;
  }

  getSessionId() {
    return this.sessionId;
  }

  isBusy() {
    return Boolean(this.activeTurn);
  }

  async start() {
    if (this.started) return this.sessionId;
    this.started = true;
    this.sessionId = `mock-pi-${randomUUID().slice(0, 8)}`;

    await this.hudBridge?.emitEvent({
      type: "session.created",
      session_id: this.sessionId,
      cwd: this.cwd,
      title: this.title,
    });

    return this.sessionId;
  }

  async sendMessage(text, { sessionId, requireReply = false, attachments } = {}) {
    if (!this.started) await this.start();
    const basePrompt = String(text ?? "").trim();
    if (!basePrompt) {
      throw new Error("Prompt text must not be empty");
    }

    if (this.activeTurn) {
      // Simulate steering by aborting the previous mock turn cleanly.
      await this.interrupt();
    }

    const saved = materializeAttachments(attachments);
    const promptText = appendAttachmentPaths(basePrompt, saved);

    const turnId = `turn-${randomUUID().slice(0, 8)}`;
    const turn = {
      id: turnId,
      prompt: promptText,
      attachments: saved,
      aborted: false,
      outcome: null,
      donePromise: null,
    };
    this.activeTurn = turn;

    await this.hudBridge?.emitEvent({
      type: "session.turn.started",
      session_id: this.sessionId,
      turn_id: turnId,
      prompt: promptText,
    });
    this.emit("turn_started", turn);

    turn.donePromise = this.#runMockTurn(turn, sessionId || this.sessionId);

    if (requireReply) {
      await turn.donePromise;
      if (turn.outcome?.status === "completed") {
        return { ok: true, session_id: this.sessionId, reply: turn.outcome.message || "" };
      }
      return {
        ok: false,
        session_id: this.sessionId,
        error: turn.outcome?.error || `Mock turn ended with status "${turn.outcome?.status || "unknown"}"`,
      };
    }

    return { ok: true, session_id: this.sessionId, turn_id: turnId };
  }

  async waitForTurn() {
    if (this.activeTurn?.donePromise) {
      await this.activeTurn.donePromise;
    }
  }

  async startSession({ title, text, requireReply = false, attachments } = {}) {
    if (!this.started) await this.start();

    if (this.activeTurn) {
      await this.interrupt();
    }

    const prev = this.sessionId;
    if (prev) {
      await this.hudBridge?.emitEvent({
        type: "session.ended",
        session_id: prev,
        reason: "switched",
      });
    }

    this.sessionId = `mock-pi-${randomUUID().slice(0, 8)}`;
    this.title = title || "Pi Example Session (Mock)";

    await this.hudBridge?.emitEvent({
      type: "session.created",
      session_id: this.sessionId,
      cwd: this.cwd,
      title: this.title,
    });

    if (text && String(text).trim()) {
      return this.sendMessage(text, {
        sessionId: this.sessionId,
        requireReply,
        attachments,
      });
    }

    return { ok: true, session_id: this.sessionId };
  }

  async interrupt() {
    const turn = this.activeTurn;
    if (!turn) return { ok: true, session_id: this.sessionId };
    turn.aborted = true;
    if (turn.cancelSleep) turn.cancelSleep();
    await turn.donePromise;
    return { ok: true, session_id: this.sessionId };
  }

  async triggerSampleApproval() {
    if (!this.sessionId) await this.start();
    const requestId = `req-${randomUUID().slice(0, 8)}`;
    const res = await this.hudBridge?.requestApproval({
      type: "session.request.opened",
      session_id: this.sessionId,
      turn_id: this.activeTurn?.id,
      request_id: requestId,
      kind: "permission",
      tool: "bash",
      request: {
        title: "Allow Pi mock agent to run `npm test`?",
        input: "npm test",
      },
    });
    return { requestId, ...res };
  }

  async shutdown(reason = "shutdown") {
    if (this.activeTurn) {
      await this.interrupt();
    }
    if (this.sessionId) {
      await this.hudBridge?.emitEvent({
        type: "session.ended",
        session_id: this.sessionId,
        reason,
      });
    }
  }

  async #runMockTurn(turn, sessionId) {
    try {
      const lower = turn.prompt.toLowerCase();

      if (this.demoApproval || lower.includes("approve") || lower.includes("approval")) {
        const reqId = `req-${randomUUID().slice(0, 8)}`;
        this.emit("tool_start", { toolName: "bash", args: { command: "echo hello" } });
        await this.hudBridge?.requestApproval({
          type: "session.request.opened",
          session_id: sessionId,
          turn_id: turn.id,
          request_id: reqId,
          kind: "permission",
          tool: "bash",
          request: {
            title: "Allow mock tool execution?",
            input: "echo hello",
          },
        });
        this.emit("tool_end", { toolName: "bash", isError: false });
      }

      const attachmentNote =
        turn.attachments.length > 0
          ? ` Attachments saved: ${turn.attachments.map((a) => a.path).join(", ")}. `
          : "";
      const chunks = [
        `[pi-mock] Received: "${turn.prompt}". `,
        attachmentNote || "Inspecting workspace... ",
        "Done!",
      ];

      for (const chunk of chunks) {
        await this.#sleep(turn, this.stepDelayMs);
        if (turn.aborted) {
          await this.hudBridge?.emitEvent({
            type: "session.turn.interrupted",
            session_id: sessionId,
            turn_id: turn.id,
          });
          turn.outcome = { turnId: turn.id, status: "interrupted", error: "Turn interrupted" };
          this.emit("turn_ended", turn.outcome);
          await this.hudBridge?.emitEvent({
            type: "session.waiting",
            session_id: sessionId,
            message: "Turn interrupted; waiting for next prompt",
          });
          return;
        }
        this.emit("text_delta", chunk);
      }

      if (lower.includes("fail")) {
        const error = "Simulated Pi turn failure (triggered by 'fail' in prompt)";
        await this.hudBridge?.emitEvent({
          type: "session.turn.failed",
          session_id: sessionId,
          turn_id: turn.id,
          error,
        });
        turn.outcome = { turnId: turn.id, status: "failed", error };
        this.emit("turn_ended", turn.outcome);
      } else {
        const reply = chunks.join("");
        await this.hudBridge?.emitEvent({
          type: "session.turn.completed",
          session_id: sessionId,
          turn_id: turn.id,
          message: reply,
          usage: {
            model: "pi-mock-v1",
            input_tokens: Math.max(12, turn.prompt.length),
            output_tokens: reply.length,
          },
        });
        turn.outcome = { turnId: turn.id, status: "completed", message: reply };
        this.emit("turn_ended", turn.outcome);
      }

      await this.hudBridge?.emitEvent({
        type: "session.waiting",
        session_id: sessionId,
        message: "Waiting for next prompt",
      });
    } finally {
      if (this.activeTurn === turn) {
        this.activeTurn = null;
      }
    }
  }

  #sleep(turn, ms) {
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        turn.cancelSleep = null;
        resolve();
      }, ms);
      turn.cancelSleep = () => {
        clearTimeout(timer);
        turn.cancelSleep = null;
        resolve();
      };
    });
  }
}
