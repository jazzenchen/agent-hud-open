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
import { SessionPool } from "./session-pool.mjs";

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
  console.log(`Agent HUD Pi Example Agent Server (${DEFAULT_AGENT_ID})

Usage:
  node src/index.mjs [options]

Options:
  --mock              Run offline mock Pi runners (no API key or pi CLI needed)
  --smoke-test        Run self-contained multi-session bidirectional smoke test
  --register          Register "${DEFAULT_AGENT_ID}" (with icon) in Agent HUD's custom-agents.json and exit
  --demo-approval     Emit a sample session.request.opened event during mock turns
  --agent-id <id>     Custom agent ID (default: ${DEFAULT_AGENT_ID})
  --name <name>       Display name (default: ${DEFAULT_AGENT_NAME})
  --cwd <path>        Default working directory for sessions (default: current directory)
  --pi-bin <path>     Path to pi binary (default: "pi")
  --data-dir <path>   Override Agent HUD data directory (default: AGENTHUD_DATA_DIR / platform default)
  -h, --help          Show this help

Interactive commands (TTY mode):
  /new [title]               Spawn a new Pi session (keeps existing sessions alive)
  /sessions                  List all active Pi sessions in the pool
  /use <session_id>          Switch the REPL's active Pi session
  /abort                     Interrupt the active session's turn
  /approval                  Emit a sample session.request.opened tool approval request
  /hud list                  Call Agent HUD list_sessions via hud_call
  /hud send <to> <text>      Send a message to another Agent HUD session via hud_call
  /hud start <client> <text> Start a session on another Agent HUD client via hud_call
  /status                    Show bridge connection and session pool status
  /quit                      End all sessions and exit`);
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

  const pool = new SessionPool({
    hudBridge: bridge,
    mock: true,
    cwd: process.cwd(),
    stepDelayMs: 40,
    demoApproval: true,
  });
  bridge.setCommandHandler((cmd) => pool.handleCommand(cmd));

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

    // 2. Connect + verify `hello` (icon + full capabilities) + 0 idle sessions at startup
    const connected = await bridge.connect();
    assert.equal(connected, true, "bridge should connect to ephemeral custom-bridge.sock");
    assert.equal(pool.size(), 0, "headless server should start with 0 idle sessions");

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

    // 3. Spawn two concurrent sessions via `start_session`
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-start-1",
        action: "start_session",
        title: "Session Alpha",
      }) + "\n",
    );
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-start-2",
        action: "start_session",
        title: "Session Beta",
      }) + "\n",
    );

    const start1 = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-start-1",
      "command_result cmd-start-1",
    );
    const start2 = await waitForFrame(
      (f) => f.type === "command_result" && f.id === "cmd-start-2",
      "command_result cmd-start-2",
    );
    assert.equal(start1.ok, true);
    assert.equal(start2.ok, true);
    const session1 = start1.session_id;
    const session2 = start2.session_id;
    assert.notEqual(session1, session2, "two start_session calls must produce distinct session IDs");
    assert.equal(pool.size(), 2, "both sessions must remain alive simultaneously");

    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.created" && f.event.session_id === session1,
      "session.created #1",
    );
    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.created" && f.event.session_id === session2,
      "session.created #2",
    );

    // 4. Send concurrent messages to session #1 (with attachment) and session #2:
    //    command_result returns immediately once delivered; replies arrive asynchronously via session.turn.completed.
    const sampleAttachmentContent = "hello from attachment\n";
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-msg-1",
        action: "send_message",
        session_id: session1,
        text: "Alpha task with approval",
        attachments: [
          {
            name: "notes.txt",
            mime: "text/plain",
            base64: Buffer.from(sampleAttachmentContent, "utf8").toString("base64"),
          },
        ],
      }) + "\n",
    );
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-msg-2",
        action: "send_message",
        session_id: session2,
        text: "Beta parallel task",
      }) + "\n",
    );

    const [msg1Result, msg2Result] = await Promise.all([
      waitForFrame((f) => f.type === "command_result" && f.id === "cmd-msg-1", "command_result cmd-msg-1"),
      waitForFrame((f) => f.type === "command_result" && f.id === "cmd-msg-2", "command_result cmd-msg-2"),
    ]);

    assert.equal(msg1Result.ok, true);
    assert.equal(msg1Result.session_id, session1);
    assert.equal(msg1Result.reply, undefined, "send_message must return immediately without blocking for reply");
    assert.equal(msg2Result.ok, true);
    assert.equal(msg2Result.session_id, session2);
    assert.equal(msg2Result.reply, undefined, "send_message must return immediately without blocking for reply");

    const [completed1, completed2] = await Promise.all([
      waitForFrame(
        (f) =>
          f.type === "event" &&
          f.event?.type === "session.turn.completed" &&
          f.event.session_id === session1 &&
          f.event.message?.includes("Alpha task"),
        "session.turn.completed #1",
      ),
      waitForFrame(
        (f) =>
          f.type === "event" &&
          f.event?.type === "session.turn.completed" &&
          f.event.session_id === session2 &&
          f.event.message?.includes("Beta parallel task"),
        "session.turn.completed #2",
      ),
    ]);

    const savedPathMatch = completed1.event.message.match(/(\S+agent-hud-pi-attachments\S+notes\.txt)/);
    assert.ok(savedPathMatch, "session #1 completed message should reference saved attachment path");
    assert.equal(existsSync(savedPathMatch[1]), true, "saved attachment file should exist");
    assert.equal(readFileSync(savedPathMatch[1], "utf8"), sampleAttachmentContent);
    assert.ok(
      !completed2.event.message.includes("Alpha task"),
      "session #2 completed message must not leak session #1 prompt",
    );

    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.request.opened" && f.event.session_id === session1,
      "session.request.opened on session1",
    );

    // 5. Interrupt session #1 mid-turn while session #2 runs to completion undisturbed
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-long-1",
        action: "send_message",
        session_id: session1,
        text: "Long Alpha task to interrupt",
      }) + "\n",
    );
    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-ok-2",
        action: "send_message",
        session_id: session2,
        text: "Beta finishes undisturbed",
      }) + "\n",
    );

    const [long1Ack, ok2Ack] = await Promise.all([
      waitForFrame((f) => f.type === "command_result" && f.id === "cmd-long-1", "command_result cmd-long-1"),
      waitForFrame((f) => f.type === "command_result" && f.id === "cmd-ok-2", "command_result cmd-ok-2"),
    ]);
    assert.equal(long1Ack.ok, true);
    assert.equal(ok2Ack.ok, true);

    serverSocket.write(
      JSON.stringify({
        type: "command",
        id: "cmd-int-1",
        action: "interrupt",
        session_id: session1,
      }) + "\n",
    );

    const [int1Result, completed2AfterInt] = await Promise.all([
      waitForFrame((f) => f.type === "command_result" && f.id === "cmd-int-1", "command_result cmd-int-1"),
      waitForFrame(
        (f) =>
          f.type === "event" &&
          f.event?.type === "session.turn.completed" &&
          f.event.session_id === session2 &&
          f.event.message?.includes("Beta finishes undisturbed"),
        "session.turn.completed #2 after interrupt",
      ),
    ]);
    assert.equal(int1Result.ok, true);
    assert.equal(int1Result.session_id, session1);
    assert.ok(
      completed2AfterInt.event.message?.includes("Beta finishes undisturbed"),
      "session #2 must complete despite session #1 interrupt",
    );

    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.turn.interrupted" && f.event.session_id === session1,
      "session.turn.interrupted on session1",
    );

    // 6. Reverse control: `hud_call` -> `hud_result` round-trip
    const hudRes = await bridge.hudCall("list_sessions", {});
    assert.equal(hudRes.method, "list_sessions");
    assert.equal(hudRes.sessions[0].id, "codex:demo-1");

    // 7. Shutdown all sessions -> verify `session.ended` emitted for both session1 and session2
    await pool.shutdownAll("smoke-test-done");
    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.ended" && f.event.session_id === session1,
      "session.ended #1",
    );
    await waitForFrame(
      (f) => f.type === "event" && f.event?.type === "session.ended" && f.event.session_id === session2,
      "session.ended #2",
    );

    console.log("Smoke test passed!");
    console.log(`  frames received: ${receivedFrames.length}`);
    console.log(`  hello.icon:      ${hello.icon.length} bytes (PNG data URL)`);
    console.log(`  capabilities:    ${JSON.stringify(hello.capabilities)}`);
    console.log(`  multi-session:   ok (2 concurrent sessions: ${session1}, ${session2})`);
    console.log(`  async replies:   ok (immediate ack + async session.turn.completed + attachment + isolated interrupt)`);
    console.log(`  hud_call:        ok (list_sessions -> ${hudRes.sessions.length} session)`);
  } finally {
    await pool.shutdownAll("cleanup").catch(() => {});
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

async function runServer(opts) {
  const dataDir = resolveDataDir(opts.dataDir);
  const socketPath = resolveBridgeSocketPath(dataDir);

  const bridge = new HudBridge({
    agentId: opts.agentId,
    name: opts.name,
    dataDir,
    socketPath,
    logger: (msg) => console.error(msg),
  });

  const pool = new SessionPool({
    hudBridge: bridge,
    mock: opts.mock,
    cwd: opts.cwd,
    piBin: opts.piBin,
    demoApproval: opts.demoApproval,
    logger: (msg) => console.error(msg),
  });

  bridge.setCommandHandler((cmd) => pool.handleCommand(cmd));

  let rl = null;
  let keepAlive = null;

  pool.on("text_delta", ({ sessionId, delta }) => {
    if (rl && sessionId === pool.getActiveSessionId()) {
      process.stdout.write(delta);
    }
  });
  pool.on("tool_start", ({ sessionId, toolName }) => {
    if (rl && sessionId === pool.getActiveSessionId()) {
      console.log(`\n[tool:start] ${toolName}`);
    }
  });
  pool.on("tool_end", ({ sessionId, toolName, isError }) => {
    if (rl && sessionId === pool.getActiveSessionId()) {
      console.log(`[tool:end] ${toolName}${isError ? " (error)" : ""}`);
    }
  });
  pool.on("turn_ended", ({ sessionId, status, error }) => {
    if (rl) {
      const prefix = sessionId === pool.getActiveSessionId() ? "" : `[${sessionId}] `;
      console.log(`\n${prefix}[turn:${status}]${error ? ` ${error}` : ""}`);
      rl.prompt();
    }
  });

  const connected = await bridge.connect();
  const isInteractive = Boolean(process.stdin.isTTY);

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
    await pool.shutdownAll("shutdown").catch(() => {});
    bridge.close();
    process.exit(0);
  };

  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);

  if (!isInteractive) {
    // Headless managed server mode: start lightweight with 0 idle pi child processes
    // and spawn independent sessions on demand until SIGTERM/SIGINT.
    console.log(`Pi Agent Server started (${opts.mock ? "mock mode" : `pi RPC: ${opts.piBin}`}, headless, 0 idle sessions)`);
    console.log(`  agent_id: ${opts.agentId}`);
    console.log(`  bridge:   ${connected ? `connected (${socketPath})` : `fallback CLI (${socketPath} unavailable)`}`);
    keepAlive = setInterval(() => {}, 60_000);
    return;
  }

  const initial = await pool.startSession({});
  console.log(`Pi Agent Server started (${opts.mock ? "mock mode" : `pi RPC: ${opts.piBin}`}, interactive)`);
  console.log(`  agent_id:   ${opts.agentId}`);
  console.log(`  session_id: ${initial.session_id}`);
  console.log(`  bridge:     ${connected ? `connected (${socketPath})` : `fallback CLI (${socketPath} unavailable)`}`);
  console.log(`Type a prompt, or /new, /sessions, /use <id>, /abort, /approval, /hud list|send|start, /status, /quit.\n`);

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
              active_session_id: pool.getActiveSessionId(),
              session_count: pool.size(),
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
      if (trimmed === "/sessions") {
        console.log(JSON.stringify(pool.list(), null, 2));
        rl.prompt();
        return;
      }
      if (trimmed.startsWith("/use")) {
        const target = trimmed.slice(4).trim();
        if (!target) {
          console.error("Usage: /use <session_id>");
        } else {
          const active = pool.setActiveSession(target);
          console.log(`[session] switched active session to ${active}`);
        }
        rl.prompt();
        return;
      }
      if (trimmed === "/abort") {
        await pool.interrupt(pool.getActiveSessionId());
        rl.prompt();
        return;
      }
      if (trimmed === "/approval") {
        const res = await pool.triggerSampleApproval(pool.getActiveSessionId());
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
        const res = await pool.startSession({ title });
        console.log(`[session] started ${res.session_id} (pool size: ${pool.size()})`);
        rl.prompt();
        return;
      }

      await pool.sendMessage(trimmed, { sessionId: pool.getActiveSessionId() });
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

  await runServer(opts);
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
});
