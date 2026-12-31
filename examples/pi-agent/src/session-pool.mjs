import { EventEmitter } from "node:events";
import { MockPiRunner, PiRunner } from "./pi-runner.mjs";

/**
 * Multi-session pool (`Map<sessionId, PiRunner | MockPiRunner>`) backing the
 * headless Pi Agent Server.
 *
 * In headless mode, starts with 0 idle `pi` child processes and spawns
 * independent sessions on demand via `start_session` or `send_message`.
 */
export class SessionPool extends EventEmitter {
  constructor(options = {}) {
    super();
    this.hudBridge = options.hudBridge;
    this.mock = Boolean(options.mock);
    this.cwd = options.cwd || process.cwd();
    this.piBin = options.piBin || process.env.PI_BIN || "pi";
    this.piArgs = options.piArgs || [];
    this.demoApproval = Boolean(options.demoApproval);
    this.stepDelayMs = options.stepDelayMs;
    this.logger = options.logger || (() => {});

    this.sessions = new Map();
    this.activeSessionId = null;
  }

  size() {
    return this.sessions.size;
  }

  getActiveSessionId() {
    return this.activeSessionId;
  }

  setActiveSession(sessionId) {
    if (!this.sessions.has(sessionId)) {
      throw new Error(`Unknown session: ${sessionId}`);
    }
    this.activeSessionId = sessionId;
    return sessionId;
  }

  list() {
    return Array.from(this.sessions.entries()).map(([id, runner]) => ({
      session_id: id,
      title: runner.title,
      cwd: runner.cwd,
      busy: runner.isBusy(),
      active: id === this.activeSessionId,
    }));
  }

  /**
   * Create a brand-new independent Pi session without disturbing existing sessions.
   * Starts any initial prompt asynchronously and returns `{ ok: true, session_id }` immediately;
   * the assistant reply is delivered asynchronously via `session.turn.completed`.
   */
  async startSession({ title, text, cwd, attachments } = {}) {
    const runner = this.#createRunner({ cwd, title });
    const sessionId = await runner.start();

    this.sessions.set(sessionId, runner);
    this.activeSessionId = sessionId;

    runner.on("exit", () => {
      this.sessions.delete(sessionId);
      if (this.activeSessionId === sessionId) {
        const remaining = Array.from(this.sessions.keys());
        this.activeSessionId = remaining.length > 0 ? remaining[remaining.length - 1] : null;
      }
    });

    if (text && String(text).trim()) {
      await runner.sendMessage(text, {
        sessionId,
        requireReply: false,
        attachments,
      });
    }

    return { ok: true, session_id: sessionId };
  }

  /**
   * Route a message strictly to the targeted session_id, start the turn asynchronously,
   * and return `{ ok: true, session_id }` immediately once delivered.
   * When session_id is omitted or "default", uses the active/most-recent session
   * (or lazily spawns one if the pool is empty).
   */
  async sendMessage(text, { sessionId, attachments } = {}) {
    const runner = await this.#resolveRunner(sessionId, { allowCreate: true });
    const resolvedId = runner.getSessionId();
    this.activeSessionId = resolvedId;
    await runner.sendMessage(text, {
      sessionId: resolvedId,
      requireReply: false,
      attachments,
    });
    return { ok: true, session_id: resolvedId };
  }

  /**
   * Interrupt only the targeted session_id without affecting sibling sessions.
   */
  async interrupt(sessionId) {
    const runner = await this.#resolveRunner(sessionId, { allowCreate: false });
    if (!runner) {
      if (sessionId && sessionId !== "default") {
        return { ok: false, session_id: sessionId, error: `Unknown session: ${sessionId}` };
      }
      return { ok: true, session_id: undefined };
    }
    return runner.interrupt();
  }

  async triggerSampleApproval(sessionId) {
    const runner = await this.#resolveRunner(sessionId, { allowCreate: true });
    return runner.triggerSampleApproval();
  }

  async handleCommand(cmd) {
    switch (cmd.action) {
      case "send_message":
        return this.sendMessage(cmd.text, {
          sessionId: cmd.session_id,
          attachments: cmd.attachments,
        });
      case "start_session":
        return this.startSession({
          title: cmd.title,
          text: cmd.text,
          cwd: cmd.cwd,
          attachments: cmd.attachments,
        });
      case "interrupt":
        return this.interrupt(cmd.session_id);
      default:
        return {
          ok: false,
          session_id: cmd.session_id || this.activeSessionId || undefined,
          error: `Unsupported action: ${cmd.action}`,
        };
    }
  }

  async shutdownAll(reason = "shutdown") {
    const entries = Array.from(this.sessions.values());
    this.sessions.clear();
    this.activeSessionId = null;
    await Promise.allSettled(entries.map((runner) => runner.shutdown(reason)));
  }

  async #resolveRunner(sessionId, { allowCreate = false } = {}) {
    if (sessionId && sessionId !== "default") {
      const exact = this.sessions.get(sessionId);
      if (!exact) {
        if (!allowCreate) return null;
        throw new Error(`Unknown session: ${sessionId}`);
      }
      return exact;
    }

    if (this.activeSessionId && this.sessions.has(this.activeSessionId)) {
      return this.sessions.get(this.activeSessionId);
    }

    if (this.sessions.size > 0) {
      const last = Array.from(this.sessions.values()).at(-1);
      if (last) return last;
    }

    if (!allowCreate) return null;

    const created = await this.startSession({});
    return this.sessions.get(created.session_id);
  }

  #createRunner({ cwd, title } = {}) {
    const effectiveCwd = cwd || this.cwd;
    const runner = this.mock
      ? new MockPiRunner({
          hudBridge: this.hudBridge,
          cwd: effectiveCwd,
          title: title || "Pi Example Session (Mock)",
          stepDelayMs: this.stepDelayMs,
          demoApproval: this.demoApproval,
        })
      : new PiRunner({
          hudBridge: this.hudBridge,
          cwd: effectiveCwd,
          title: title || "Pi Example Session",
          piBin: this.piBin,
          piArgs: this.piArgs,
          logger: this.logger,
        });

    runner.on("text_delta", (delta) => {
      this.emit("text_delta", { sessionId: runner.getSessionId(), delta });
    });
    runner.on("tool_start", (info) => {
      this.emit("tool_start", { sessionId: runner.getSessionId(), ...info });
    });
    runner.on("tool_end", (info) => {
      this.emit("tool_end", { sessionId: runner.getSessionId(), ...info });
    });
    runner.on("turn_started", (turn) => {
      this.emit("turn_started", { sessionId: runner.getSessionId(), turn });
    });
    runner.on("turn_ended", (outcome) => {
      this.emit("turn_ended", { sessionId: runner.getSessionId(), ...outcome });
    });

    return runner;
  }
}
