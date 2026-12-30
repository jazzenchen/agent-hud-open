#!/usr/bin/env node
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import net from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import readline from "node:readline";
import {
  DEFAULT_AGENT_ID,
  DEFAULT_AGENT_NAME,
  HudBridge,
  registerCustomAgent,
  resolveBridgeSocketPath,
  resolveDataDir,
} from "./hud-bridge.mjs";
import { MockPiRunner, PiRunner } from "./pi-runner.mjs";

function parseArgs(argv) {
  const opts = {
    mock: false,
    smokeTest: false,
    register: false,
    demoApproval: false,
    help: false,
    agentId: DEFAULT_AGENT_ID,
    name: DEFAULT_AGENT_NAME,
    cwd: process.cwd(),
    piBin: process.env.PI_BIN || "pi",
    dataDir: undefined,
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    switch (arg) {
      case "--mock":
        opts.mock = true;
        break;
      case "--smoke-test":
        opts.smokeTest = true;
        opts.mock = true;
        break;
      case "--register":
        opts.register = true;
        break;
      case "--demo-approval":
        opts.demoApproval = true;
        break;
      case "--agent-id":
        opts.agentId = argv[++i];
        break;
      case "--name":
        opts.name = argv[++i];
        break;
      case "--cwd":
        opts.cwd = argv[++i];
        break;
      case "--pi-bin":
        opts.piBin = argv[++i];
        break;
      case "--data-dir":
        opts.dataDir = argv[++i];
        break;
      case "-h":
      case "--help":
        opts.help = true;
        break;
      default:
        throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return opts;
}

function printHelp() {
  console.log(`Agent HUD Pi Example Agent (${DEFAULT_AGENT_ID})

Usage:
  node src/index.mjs [options]

Options:
  --mock              Run offline mock Pi runner (no API key or pi CLI needed)
  --smoke-test        Run self-contained bidirectional smoke test against an ephemeral Unix socket
  --register          Register "${DEFAULT_AGENT_ID}" (with icon) in Agent HUD's custom-agents.json and exit
  --demo-approval     Emit a sample session.request.opened event during mock turns
  --agent-id <id>     Custom agent ID (default: ${DEFAULT_AGENT_ID})
  --name <name>       Display name (default: ${DEFAULT_AGENT_NAME})
  --cwd <path>        Working directory reported to Agent HUD (default: current directory)
  --pi-bin <path>     Path to pi binary (default: "pi")
  --data-dir <path>   Override Agent HUD data directory (default: AGENTHUD_DATA_DIR / platform default)
  -h, --help          Show this help

Interactive commands (while running):
  /new [title]              Start a new Pi session
  /abort                    Interrupt the active turn
  /approval                 Emit a sample session.request.opened tool approval request
  /hud list                 Call Agent HUD list_sessions via hud_call
  /hud send <to> <text>     Send a message to another Agent HUD session via hud_call
  /hud start <client> <text> Start a session on another Agent HUD client via hud_call
  /status                   Show bridge connection and session status
  /quit                     End session and exit`);
}

function createCommandRouter(runner) {
  return async (cmd) => {
    switch (cmd.action) {
      case "send_message":
        return runner.sendMessage(cmd.text, {
          sessionId: cmd.session_id,
          requireReply: Boolean(cmd.require_reply),
          attachments: cmd.attachments,
          timeoutMs: cmd.timeout_ms,
        });
      case "start_session":
        return runner.startSession({
          title: cmd.title,
          text: cmd.text,
          requireReply: Boolean(cmd.require_reply),
          attachments: cmd.attachments,
          timeoutMs: cmd.timeout_ms,
        });
      case "interrupt":
        return runner.interrupt();
      default:
        return {
          ok: false,
          session_id: runner.getSessionId() || cmd.session_id,
          error: `Unsupported action: ${cmd.action}`,
        };
    }
  };
}

async function runSmokeTest() {
  const tempDir = mkdtempSync(join(tmpdir(), "agent-hud-pi-smoke-"));
  const socketPath = join(tempDir, "custom-bridge.sock");

  const receivedFrames = [];
  let serverSocket = null;

  const waitForFrame = (predicate, label, timeoutMs = 4000) =>
    new Promise((resolve, reject) => {
      const existing = receivedFrames.find(predicate);
      if (existing) {
        resolve(existing);
        return;
      }
      const start = Date.now();
      const interval = setInterval(() => {
        const match = receivedFrames.find(predicate);
        if (match) {
          clearInterval(interval);
          resolve(match);
        } else if (Date.now() - start > timeoutMs) {
          clearInterval(interval);
          reject(new Error(`Timed out waiting for ${label}`));
        }
      }, 15);
    });

  const server = net.createServer((sock) => {
    serverSocket = sock;
    let buf = "";
    sock.on("data", (chunk) => {
      buf += chunk.toString("utf8");
      let idx;
      while ((idx = buf.indexOf("\n")) !== -1) {
        const line = buf.slice(0, idx).trim();
        buf = buf.slice(idx + 1);
        if (!line) continue;
        const parsed = JSON.parse(line);
        receivedFrames.push(parsed);

        // Echo mock hud_result for reverse-control hud_call frames
        if (parsed.type === "hud_call") {
          sock.write(
            JSON.stringify({
              type: "hud_result",
              id: parsed.id,
              ok: true,
              result: {
                method: parsed.method,
                sessions: [{ id: "codex:demo-1", title: "Demo Codex Session" }],
              },
            }) + "\n",
          );
        }
      }
    });
  });

  await new Promise((resolve) => server.listen(socketPath, resolve));

  const bridge = new HudBridge({
    agentId: DEFAULT_AGENT_ID,
    name: DEFAULT_AGENT_NAME,
    dataDir: tempDir,
    socketPath,
    reconnect: false,
  });

  const runner = new MockPiRunner({
    hudBridge: bridge,
    cwd: process.cwd(),
    stepDelayMs: 40,
    demoApproval: true,
  });
  bridge.setCommandHandler(createCommandRouter(runner));

  try {
    // 1. Register in ephemeral tempDir (never touches real user config) & verify { name, icon }
    const reg = registerCustomAgent(DEFAULT_AGENT_ID, DEFAULT_AGENT_NAME, tempDir);
    assert.equal(reg.agentId, DEFAULT_AGENT_ID);
    const registryJson = JSON.parse(readFileSync(reg.registryPath, "utf8"));
    assert.equal(registryJson[DEFAULT_AGENT_ID]?.name, DEFAULT_AGENT_NAME);
    assert.ok(
      registryJson[DEFAULT_AGENT_ID]?.icon?.startsWith("data:image/png;base64,"),
      "custom-agents.json entry should include PNG data URL icon",
    );

    // 2. Connect + verify `hello` (icon + full capabilities)
    const connected = await bridge.connect();
    assert.equal(connected, true, "bridge should connect to ephemeral custom-bridge.sock");
    const hello = await waitForFrame((f) => f.type === "hello", "hello frame");
    assert.equal(hello.agent_id, DEFAULT_AGENT_ID);
    assert.equal(hello.version, 1);
    assert.ok(hello.icon?.startsWith("data:image/png;base64,"), "hello.icon must be a PNG data URL");
    assert.equal(hello.capabilities.send, true);
    assert.equal(hello.capabilities.start, true);
    assert.equal(hello.capabilities.interrupt, true);
    assert.equal(hello.capabilities.hud_call, true);
    assert.equal(hello.capabilities.files, true);
    assert.equal(hello.capabilities.downloads, false);

    // 3. Start runner + verify `session.created`
    const initialSessionId = await runner.start();
    const created = await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.created" && f.event.session_id === initialSessionId,
      "session.created",
    );
    assert.equal(created.event.session_id, initialSessionId);

    // 4. Send downstream `send_message` with `require_reply: true` and `attachments`
    const sampleAttachmentContent = "hello from attachment\n";
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-1",
        action: "send_message",
        session_id: initialSessionId,
        text: "Run checks with approval",
        require_reply: true,
        attachments: [
          {
            name: "notes.txt",
            mime: "text/plain",
            base64: Buffer.from(sampleAttachmentContent, "utf8").toString("base64"),
          },
        ],
      }) + "\n",
    );

    const cmd1Result = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-1",
      "command_result cmd-1",
    );
    assert.equal(cmd1Result.ok, true);
    assert.equal(cmd1Result.session_id, initialSessionId);
    assert.ok(typeof cmd1Result.reply === "string" && cmd1Result.reply.includes("Done!"), "require_reply must return reply");
    const savedPathMatch = cmd1Result.reply.match(/(\S+agent-hud-pi-attachments\S+notes\.txt)/);
    assert.ok(savedPathMatch, "reply should reference saved attachment path");
    assert.equal(existsSync(savedPathMatch[1]), true, "saved attachment file should exist");
    assert.equal(readFileSync(savedPathMatch[1], "utf8"), sampleAttachmentContent);

    await waitForFrame((f) => f.type === "event" && f.event?.type === "session.turn.started", "session.turn.started");
    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.request.opened",
      "session.request.opened",
    );
    const completed = await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.turn.completed",
      "session.turn.completed",
    );
    assert.ok(completed.event.usage?.output_tokens > 0);
    await waitForFrame((f) => f.type === "event" && f.event?.type === "session.waiting", "session.waiting");

    // 5. Reverse control: `hud_call` -> `hud_result` round-trip
    const hudRes = await bridge.hudCall("list_sessions", {});
    assert.equal(hudRes.method, "list_sessions");
    assert.equal(hudRes.sessions[0].id, "codex:demo-1");

    // 6. Send downstream `send_message` (immediate, require_reply falsy) then `interrupt`
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-2",
        action: "send_message",
        session_id: initialSessionId,
        text: "Long task to interrupt",
      }) + "\n",
    );
    const cmd2Result = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-2",
      "command_result cmd-2",
    );
    assert.equal(cmd2Result.ok, true);
    assert.equal(cmd2Result.reply, undefined, "immediate send_message should not include reply");

    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-3",
        action: "interrupt",
        session_id: initialSessionId,
      }) + "\n",
    );
    const cmd3Result = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-3",
      "command_result cmd-3",
    );
    assert.equal(cmd3Result.ok, true);
    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.turn.interrupted",
      "session.turn.interrupted",
    );

    // 7. Send downstream `start_session` -> verify new `session.created`
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-4",
        action: "start_session",
        title: "Fresh Pi Session",
      }) + "\n",
    );
    const cmd4Result = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-4",
      "command_result cmd-4",
    );
    assert.equal(cmd4Result.ok, true);
    assert.notEqual(cmd4Result.session_id, initialSessionId);

    // 8. Shutdown -> verify `session.ended`
    await runner.shutdown("smoke-test-done");
    await waitForFrame(
      (f) =>
        f.type === "event" &&
        f.event?.type === "session.ended" &&
        f.event.session_id === cmd4Result.session_id,
      "session.ended",
    );

    const eventTypes = receivedFrames
      .filter((f) => f.type === "event")
      .map((f) => f.event.type);

    console.log("Smoke test passed!");
    console.log(`  frames received: ${receivedFrames.length}`);
    console.log(`  hello.icon:      ${hello.icon.length} bytes (PNG data URL)`);
    console.log(`  capabilities:    ${JSON.stringify(hello.capabilities)}`);
    console.log(`  require_reply:   ok (with attachment saved & verified)`);
    console.log(`  hud_call:        ok (list_sessions -> ${hudRes.sessions.length} session)`);
    console.log(`  events verified: ${eventTypes.join(" -> ")}`);
  } finally {
    bridge.close();
    server.close();
    rmSync(tempDir, { recursive: true, force: true });
  }
}

async function handleHudSlashCommand(bridge, rest) {
  const tokens = rest.trim().split(/\s+/).filter(Boolean);
  const sub = tokens[0];
  if (sub === "list") {
    const res = await bridge.hudCall("list_sessions", {});
    console.log(JSON.stringify(res, null, 2));
    return;
  }
  if (sub === "send") {
    const to = tokens[1];
    const text = rest.replace(/^\s*send\s+\S+\s*/, "").trim();
    if (!to || !text) {
      console.error("Usage: /hud send <to> <text>");
      return;
    }
    const res = await bridge.hudCall("send_message", { to, text });
    console.log(JSON.stringify(res, null, 2));
    return;
  }
  if (sub === "start") {
    const client = tokens[1];
    const text = rest.replace(/^\s*start\s+\S+\s*/, "").trim();
    if (!client || !text) {
      console.error("Usage: /hud start <client> <text>");
      return;
    }
    const res = await bridge.hudCall("start_session", { client, text });
    console.log(JSON.stringify(res, null, 2));
    return;
  }
  console.error("Usage: /hud list | /hud send <to> <text> | /hud start <client> <text>");
}

async function runInteractive(opts) {
  const dataDir = resolveDataDir(opts.dataDir);
  const socketPath = resolveBridgeSocketPath(dataDir);

  const bridge = new HudBridge({
    agentId: opts.agentId,
    name: opts.name,
    dataDir,
    socketPath,
    logger: (msg) => console.error(msg),
  });

  const runner = opts.mock
    ? new MockPiRunner({
        hudBridge: bridge,
        cwd: opts.cwd,
        demoApproval: opts.demoApproval,
      })
    : new PiRunner({
        hudBridge: bridge,
        cwd: opts.cwd,
        piBin: opts.piBin,
        logger: (msg) => console.error(msg),
      });

  bridge.setCommandHandler(createCommandRouter(runner));

  let rl = null;
  let keepAlive = null;

  runner.on("text_delta", (delta) => {
    if (rl) process.stdout.write(delta);
  });
  runner.on("tool_start", ({ toolName }) => {
    if (rl) console.log(`\n[tool:start] ${toolName}`);
  });
  runner.on("tool_end", ({ toolName, isError }) => {
    if (rl) console.log(`[tool:end] ${toolName}${isError ? " (error)" : ""}`);
  });
  runner.on("turn_ended", ({ status, error }) => {
    if (rl) {
      console.log(`\n[turn:${status}]${error ? ` ${error}` : ""}`);
      rl.prompt();
    }
  });

  const connected = await bridge.connect();
  const sessionId = await runner.start();

  const isInteractive = Boolean(process.stdin.isTTY);
  console.log(`Pi Example Agent started (${opts.mock ? "mock mode" : `pi RPC: ${opts.piBin}`}, ${isInteractive ? "interactive" : "headless"})`);
  console.log(`  agent_id:   ${opts.agentId}`);
  console.log(`  session_id: ${sessionId}`);
  console.log(`  bridge:     ${connected ? `connected (${socketPath})` : `fallback CLI (${socketPath} unavailable)`}`);

  let shuttingDown = false;
  const shutdown = async () => {
    if (shuttingDown) return;
    shuttingDown = true;
    if (keepAlive) {
      clearInterval(keepAlive);
      keepAlive = null;
    }
    if (rl) {
      rl.close();
      rl = null;
    }
    await runner.shutdown("user-exit").catch(() => {});
    bridge.close();
    process.exit(0);
  };

  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);

  if (!isInteractive) {
    // Managed background mode (e.g. spawned by Agent HUD with stdin: null / EOF).
    // Stay alive serving custom-bridge.sock until SIGTERM or SIGINT.
    keepAlive = setInterval(() => {}, 60_000);
    return;
  }

  console.log(`Type a prompt, or /new, /abort, /approval, /hud list|send|start, /status, /quit.\n`);

  rl = readline.createInterface({
    input: process.stdin,
    output: process.stdout,
    prompt: "pi> ",
  });

  rl.on("line", async (line) => {
    const trimmed = line.trim();
    if (!trimmed) {
      rl.prompt();
      return;
    }

    try {
      if (trimmed === "/quit" || trimmed === "/exit") {
        await shutdown();
        return;
      }
      if (trimmed === "/status") {
        console.log(
          JSON.stringify(
            {
              agent_id: opts.agentId,
              session_id: runner.getSessionId(),
              busy: runner.isBusy(),
              bridge_connected: bridge.connected,
              socket_path: socketPath,
              capabilities: bridge.capabilities,
            },
            null,
            2,
          ),
        );
        rl.prompt();
        return;
      }
      if (trimmed === "/abort") {
        await runner.interrupt();
        rl.prompt();
        return;
      }
      if (trimmed === "/approval") {
        const res = await runner.triggerSampleApproval();
        console.log(`[approval] ${JSON.stringify(res)}`);
        rl.prompt();
        return;
      }
      if (trimmed.startsWith("/hud")) {
        await handleHudSlashCommand(bridge, trimmed.slice(4));
        rl.prompt();
        return;
      }
      if (trimmed.startsWith("/new")) {
        const title = trimmed.slice(4).trim() || undefined;
        const res = await runner.startSession({ title });
        console.log(`[session] started ${res.session_id}`);
        rl.prompt();
        return;
      }

      await runner.sendMessage(trimmed);
    } catch (err) {
      console.error(`[error] ${err instanceof Error ? err.message : String(err)}`);
      rl.prompt();
    }
  });

  rl.prompt();
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) {
    printHelp();
    return;
  }

  if (opts.register) {
    const res = registerCustomAgent(opts.agentId, opts.name, opts.dataDir);
    console.log(
      `${res.alreadyRegistered ? "Already registered" : "Registered"} "${res.agentId}" ("${res.displayName}"${res.icon ? ", with icon" : ""}) in ${res.registryPath}`,
    );
    return;
  }

  if (opts.smokeTest) {
    await runSmokeTest();
    return;
  }

  await runInteractive(opts);
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
});
